<?php

declare(strict_types=1);

namespace Tests\E2E\Services\DocumentsDB;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ApiDocumentsDB;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\Databases\DatabasesBase;
use Tests\E2E\Traits\DatabasesUrlHelpers;
use Utopia\Database\Database;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

final class DocumentsDBCustomServerTest extends Scope
{
    // ACID and transaction permission tests need a user session; they run in the CustomClient class.
    use DatabasesBase {
        testAtomicity as private;
        testConsistency as private;
        testIsolation as private;
        testDurability as private;
        testCollectionCreatePermissionDenied as private;
        testCollectionUpdatePermissionDenied as private;
        testCommitAuthorizationFailureResetsStatus as private;
        testCollectionDeletePermissionDenied as private;
        testDocumentLevelUpdatePermissionGranted as private;
        testDocumentLevelDeletePermissionGranted as private;
        testCannotSetUnauthorizedRolePermissions as private;
        testCannotStageUnauthorizedAggregatePermissions as private;
        testStagingExpandsAggregatePermissionsForPrivilegedCallers as private;
        testStagingExpandsAggregatePermissionsForBulkCreate as private;
        testStagingExpandsAggregatePermissionsForBulkUpsert as private;
        testStagingExpandsAggregatePermissionsForBulkUpdate as private;
        testStagingRejectsScalarPermissions as private;
        testCannotSetUnauthorizedRelatedPermissions as private;
        testCannotRecreateRelatedWithUnauthorizedPermissions as private;
        testCannotStageUnauthorizedRelatedPermissionsOnUpdate as private;
        testSuccessfulStagingWithProperPermissions as private;
        testRecordRouteStagesOnlyPermittedCreate as private;
        testRecordRouteStagesOnlyPermittedUpdate as private;
        testStagingALinkByIdChecksRelatedRecordPermissions as private;
        testStagingAManyToOneLinkNeedsOnlyReadOnTheLinkedRecord as private;
        testCannotUpdateNonExistentDocument as private;
        testCannotDeleteNonExistentDocument as private;
        testCanUpdateDocumentCreatedInPreviousBatch as private;
        testUserCannotReadAnotherUsersTransaction as private;
        testUserCannotListAnotherUsersTransactions as private;
        testUserCannotUpdateAnotherUsersTransaction as private;
        testUserCannotDeleteAnotherUsersTransaction as private;
        testUserCannotAddOperationsToAnotherUsersTransaction as private;
        testUserCannotReadAnotherUsersStagedDocuments as private;
        testUserCannotStageRecordsInAnotherUsersTransaction as private;
        testUserCannotStageBulkOperations as private;
        testAuthenticatedUserCanListTheirOwnTransactions as private;
        testAuthenticatedUserCanDeleteTheirOwnTransaction as private;
    }
    use ProjectCustom;
    use SideServer;
    use ApiDocumentsDB;
    use DatabasesUrlHelpers;

    public function testTransactionsOfOtherDatabasesAreNotFound(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $database = $this->client->call(Client::METHOD_POST, '/documentsdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Transactions',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $collections = '/documentsdb/' . $database['body']['$id'] . '/collections';
        $collection = $this->client->call(Client::METHOD_POST, $collections, $headers, [
            'collectionId' => Id::unique(),
            'name' => 'Transactions',
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $documents = $collections . '/' . $collection['body']['$id'] . '/documents';
        $document = $this->client->call(Client::METHOD_POST, $documents, $headers, [
            'documentId' => 'first',
            'data' => ['name' => 'original', 'counter' => 1],
        ]);
        $this->assertSame(201, $document['headers']['status-code']);

        foreach (['/databases/transactions', '/tablesdb/transactions', '/vectorsdb/transactions'] as $path) {
            $transaction = $this->client->call(Client::METHOD_POST, $path, $headers);
            $this->assertSame(201, $transaction['headers']['status-code']);
            $transactionId = $transaction['body']['$id'];
            $own = '/documentsdb/transactions/' . $transactionId;
            $staged = ['transactionId' => $transactionId];

            foreach ([
                [Client::METHOD_GET, $own, []],
                [Client::METHOD_PATCH, $own, ['commit' => true]],
                [Client::METHOD_DELETE, $own, []],
                [Client::METHOD_GET, $documents, $staged],
                [Client::METHOD_GET, "$documents/first", $staged],
                [Client::METHOD_POST, $documents, $staged + ['documentId' => 'second', 'data' => ['name' => 'staged']]],
                [Client::METHOD_PATCH, "$documents/first", $staged + ['data' => ['name' => 'staged']]],
                [Client::METHOD_PUT, "$documents/first", $staged + ['data' => ['name' => 'staged']]],
                [Client::METHOD_PATCH, "$documents/first/counter/increment", $staged + ['value' => 1]],
                [Client::METHOD_DELETE, "$documents/first", $staged],
            ] as [$method, $url, $params]) {
                $response = $this->client->call($method, $url, $headers, $params);
                $this->assertSame(404, $response['headers']['status-code'], "$method $url");
                $this->assertSame('transaction_not_found', $response['body']['type'], "$method $url");
            }

            $pending = $this->client->call(Client::METHOD_GET, "$path/$transactionId", $headers);
            $this->assertSame(['pending', 0], [$pending['body']['status'], $pending['body']['operations']]);
        }

        $unchanged = $this->client->call(Client::METHOD_GET, "$documents/first", $headers);
        $this->assertSame(['original', 1], [$unchanged['body']['name'], $unchanged['body']['counter']]);

        // Its own transaction can be deleted.
        $transaction = $this->client->call(Client::METHOD_POST, '/documentsdb/transactions', $headers);
        $this->assertSame(201, $transaction['headers']['status-code']);
        $own = '/documentsdb/transactions/' . $transaction['body']['$id'];
        $this->assertSame(204, $this->client->call(Client::METHOD_DELETE, $own, $headers)['headers']['status-code']);
        $this->assertSame(404, $this->client->call(Client::METHOD_GET, $own, $headers)['headers']['status-code']);
    }

    public function testCommitCountsItsWritesOnce(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $database = $this->client->call(Client::METHOD_POST, '/documentsdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Counted',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];
        $collection = $this->client->call(Client::METHOD_POST, "/documentsdb/$databaseId/collections", $headers, [
            'collectionId' => 'counted',
            'name' => 'Counted',
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);

        // The loop marker keeps Rust from handing the commit to PHP.
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        $client = $rust === '' ? $this->client : (new Client())->setEndpoint($rust);
        $direct = $rust === '' ? $headers : $headers + [
            'host' => \parse_url($this->endpoint, PHP_URL_HOST),
            'x-appwrite-fallback' => '1',
        ];

        foreach (['commit' => 'committed', 'rollback' => 'rolled_back'] as $action => $status) {
            $transaction = $this->client->call(Client::METHOD_POST, '/documentsdb/transactions', $headers);
            $this->assertSame(201, $transaction['headers']['status-code']);
            $url = '/documentsdb/transactions/' . $transaction['body']['$id'];
            $create = fn (string $id): array => [
                'action' => 'create',
                'databaseId' => $databaseId,
                'collectionId' => 'counted',
                'documentId' => $id,
                'data' => ['name' => $id],
            ];
            $staged = $this->client->call(Client::METHOD_POST, "$url/operations", $headers, [
                'operations' => [$create("$action-1"), $create("$action-2")],
            ]);
            $this->assertSame(201, $staged['headers']['status-code']);
            $finished = $client->call(Client::METHOD_PATCH, $url, $direct, [$action => true], followRedirects: false);
            $this->assertSame(200, $finished['headers']['status-code']);
            $this->assertSame($status, $finished['body']['status']);
        }

        $usage = ['x-appwrite-key' => $this->getNewKey(['usage.read'])] + $headers;
        $this->assertEventually(function () use ($usage, $databaseId): void {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usage, [
                'metrics' => ['documentsdb.databases.operations.writes'],
                'queries' => [Query::equal('resourceId', [$databaseId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(2, (int) \array_sum(\array_column($response['body']['metrics'][0]['points'], 'value')));
        }, 60_000, 500);
    }

    public function testQueuedAttributeCreatesCompleteWithoutDeadlock(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes not supported');
        }

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Worker Concurrency DB',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Concurrency Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        // Flood the databases queue: API accepts immediately; worker must drain
        // serially. Parallel schema DDL on the same database deadlocks adapters.
        $keys = [];
        for ($i = 0; $i < 20; $i++) {
            $key = 'c' . $i;
            $keys[] = $key;
            $response = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => $key,
                'size' => 64,
                'required' => false,
            ]);
            $this->assertEquals(
                202,
                $response['headers']['status-code'],
                'Attribute enqueue failed for ' . $key . ': ' . \json_encode($response['body'] ?? []),
            );
        }

        foreach ($keys as $key) {
            $this->waitForAttribute($databaseId, $collectionId, $key);
        }

        foreach ($keys as $key) {
            $attribute = $this->client->call(
                Client::METHOD_GET,
                $this->getSchemaUrl($databaseId, $collectionId) . '/' . $key,
                [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ],
            );
            $this->assertEquals(200, $attribute['headers']['status-code']);
            $this->assertSame('available', $attribute['body']['status']);
            $this->assertNotSame('failed', $attribute['body']['status']);
        }
    }

    public function testCreateDocumentsDBIndexes(): void
    {
        $database = $this->client->call(
            'POST',
            '/documentsdb',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
            [
                'databaseId' => Id::unique(),
                'name' => 'DocumentsDB Indexes',
            ]
        );

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $movies = $this->client->call(
            'POST',
            '/documentsdb/' . $databaseId . '/collections',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
            [
                'collectionId' => Id::unique(),
                'name' => 'Movies',
                'documentSecurity' => true,
            ]
        );

        $this->assertEquals(201, $movies['headers']['status-code']);
        $moviesId = $movies['body']['$id'];

        $titleIndex = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'titleIndex',
            'type' => 'fulltext',
            'attributes' => ['title'],
        ]);

        $this->assertEquals(202, $titleIndex['headers']['status-code']);
        $this->assertEquals('titleIndex', $titleIndex['body']['key']);
        $this->assertEquals('fulltext', $titleIndex['body']['type']);
        $this->assertCount(1, $titleIndex['body']['attributes']);
        $this->assertEquals('title', $titleIndex['body']['attributes'][0]);

        $releaseYearIndex = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'releaseYear',
            'type' => 'key',
            'attributes' => ['releaseYear'],
        ]);

        $this->assertEquals(202, $releaseYearIndex['headers']['status-code']);
        $this->assertEquals('releaseYear', $releaseYearIndex['body']['key']);
        $this->assertEquals('key', $releaseYearIndex['body']['type']);
        $this->assertCount(1, $releaseYearIndex['body']['attributes']);
        $this->assertEquals('releaseYear', $releaseYearIndex['body']['attributes'][0]);

        $releaseWithDate1 = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'releaseYearDated',
            'type' => 'key',
            'attributes' => ['releaseYear', '$createdAt', '$updatedAt'],
        ]);

        $this->assertEquals(202, $releaseWithDate1['headers']['status-code']);
        $this->assertEquals('releaseYearDated', $releaseWithDate1['body']['key']);
        $this->assertEquals('key', $releaseWithDate1['body']['type']);
        $this->assertCount(3, $releaseWithDate1['body']['attributes']);
        $this->assertEquals('releaseYear', $releaseWithDate1['body']['attributes'][0]);
        $this->assertEquals('$createdAt', $releaseWithDate1['body']['attributes'][1]);
        $this->assertEquals('$updatedAt', $releaseWithDate1['body']['attributes'][2]);

        $releaseWithDate2 = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'birthDay',
            'type' => 'key',
            'attributes' => ['birthDay'],
        ]);

        $this->assertEquals(202, $releaseWithDate2['headers']['status-code']);
        $this->assertEquals('birthDay', $releaseWithDate2['body']['key']);
        $this->assertEquals('key', $releaseWithDate2['body']['type']);
        $this->assertCount(1, $releaseWithDate2['body']['attributes']);
        $this->assertEquals('birthDay', $releaseWithDate2['body']['attributes'][0]);

        // Failure cases
        $fulltextReleaseYear = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'releaseYearDated',
            'type' => 'fulltext',
            'attributes' => ['releaseYear'],
        ]);
        $this->assertEquals(400, $fulltextReleaseYear['headers']['status-code']);

        $noAttributes = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'none',
            'type' => 'key',
            'attributes' => [],
        ]);
        $this->assertEquals(400, $noAttributes['headers']['status-code']);

        $duplicates = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'duplicate',
            'type' => 'fulltext',
            'attributes' => ['releaseYear', 'releaseYear'],
        ]);
        $this->assertEquals(400, $duplicates['headers']['status-code']);

        $tooLong = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'tooLong',
            'type' => 'key',
            'attributes' => ['description', 'tagline'],
        ]);
        $this->assertEquals(202, $tooLong['headers']['status-code']);

        $fulltextArray = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'ft',
            'type' => 'fulltext',
            'attributes' => ['actors'],
        ]);
        $this->assertEquals(400, $fulltextArray['headers']['status-code']);

        $actorsArray = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'index-actors',
            'type' => 'key',
            'attributes' => ['actors'],
        ]);
        $this->assertEquals(202, $actorsArray['headers']['status-code']);

        $twoLevelsArray = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'index-ip-actors',
            'type' => 'key',
            'attributes' => ['releaseYear', 'actors'],
            'orders' => ['DESC', 'DESC'],
        ]);
        $this->assertEquals(202, $twoLevelsArray['headers']['status-code']);

        $unknown = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'index-unknown',
            'type' => 'key',
            'attributes' => ['Unknown'],
        ]);
        $this->assertEquals(202, $unknown['headers']['status-code']);

        $index1 = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'integers-order',
            'type' => 'key',
            'attributes' => ['integers'],
            'orders' => ['DESC'],
        ]);
        $this->assertEquals(202, $index1['headers']['status-code']);

        $index2 = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$moviesId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'integers-size',
            'type' => 'key',
            'attributes' => ['integers'],
        ]);
        $this->assertEquals(202, $index2['headers']['status-code']);

        // Let worker create indexes
        sleep(2);

        $moviesWithIndexes = $this->client->call('GET', "/documentsdb/{$databaseId}/collections/{$moviesId}", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertIsArray($moviesWithIndexes['body']['indexes']);
        $this->assertCount(10, $moviesWithIndexes['body']['indexes']);

        $this->assertEventually(function () use ($databaseId, $moviesId) {
            $movies = $this->client->call('GET', "/documentsdb/{$databaseId}/collections/{$moviesId}", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            foreach ($movies['body']['indexes'] as $index) {
                $this->assertEquals('available', $index['status']);
            }

            return true;
        }, 60000, 500);

        // The index and then its collection can be deleted.
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $collection = "/documentsdb/{$databaseId}/collections/{$moviesId}";
        $this->assertEventually(function () use ($collection, $headers): void {
            $index = $this->client->call(Client::METHOD_GET, "$collection/indexes/birthDay", $headers);
            $this->assertSame('available', $index['body']['status']);
        }, 30_000, 250);
        $this->assertSame(204, $this->client->call(Client::METHOD_DELETE, "$collection/indexes/birthDay", $headers)['headers']['status-code']);
        $this->assertEventually(function () use ($collection, $headers): void {
            $index = $this->client->call(Client::METHOD_GET, "$collection/indexes/birthDay", $headers);
            $this->assertSame(404, $index['headers']['status-code']);
        }, 30_000, 250);
        $this->assertSame(204, $this->client->call(Client::METHOD_DELETE, $collection, $headers)['headers']['status-code']);
        $this->assertSame(404, $this->client->call(Client::METHOD_GET, $collection, $headers)['headers']['status-code']);
    }

    public function testGetDocumentsDBIndexByKeyWithLengths(): void
    {
        $database = $this->client->call(
            'POST',
            '/documentsdb',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
            [
                'databaseId' => Id::unique(),
                'name' => 'DocumentsDB Index Lengths',
            ]
        );

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(
            'POST',
            "/documentsdb/{$databaseId}/collections",
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
            [
                'collectionId' => Id::unique(),
                'name' => 'Movies',
                'documentSecurity' => true,
            ]
        );

        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $create = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'lengthTestIndex',
            'type' => 'key',
            'attributes' => ['title', 'description'],
            'lengths' => [128, 200],
        ]);
        $this->assertEquals(202, $create['headers']['status-code']);

        $index = $this->client->call('GET', "/documentsdb/{$databaseId}/collections/{$collectionId}/indexes/lengthTestIndex", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $index['headers']['status-code']);
        $this->assertEquals('lengthTestIndex', $index['body']['key']);
        $this->assertEquals([128, 200], $index['body']['lengths']);

        $create = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'lengthOverrideTestIndex',
            'type' => 'key',
            'attributes' => ['actors-new'],
            'lengths' => [Database::MAX_ARRAY_INDEX_LENGTH],
        ]);
        $this->assertEquals(202, $create['headers']['status-code']);

        $index = $this->client->call('GET', "/documentsdb/{$databaseId}/collections/{$collectionId}/indexes/lengthOverrideTestIndex", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals([Database::MAX_ARRAY_INDEX_LENGTH], $index['body']['lengths']);

        $create = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'lengthCountExceededIndex',
            'type' => 'key',
            'attributes' => ['title-not-throw-error'],
            'lengths' => [128, 128],
        ]);
        $this->assertEquals(202, $create['headers']['status-code']);

        $create = $this->client->call('POST', "/documentsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'lengthTooLargeIndex',
            'type' => 'key',
            'attributes' => ['title', 'description', 'tagline', 'actors'],
            'lengths' => [256, 256, 256, 20],
        ]);
        $this->assertEquals(202, $create['headers']['status-code']);
    }

    public function testEmptyObjectFidelity(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $databaseId = Id::unique();
        $collectionId = Id::unique();

        $database = $this->client->call(Client::METHOD_POST, '/documentsdb', $headers, [
            'databaseId' => $databaseId,
            'name' => 'Object Fidelity',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);

        try {
            $collection = $this->client->call(Client::METHOD_POST, "/documentsdb/{$databaseId}/collections", $headers, [
                'collectionId' => $collectionId,
                'name' => 'Objects',
            ]);
            $this->assertSame(201, $collection['headers']['status-code']);

            $empty = $this->client->call(Client::METHOD_POST, "/documentsdb/{$databaseId}/collections/{$collectionId}/documents", $headers, [
                'documentId' => 'empty',
                'data' => new \stdClass(),
            ]);
            $this->assertSame(201, $empty['headers']['status-code']);

            $created = $this->client->call(
                Client::METHOD_POST,
                "/documentsdb/{$databaseId}/collections/{$collectionId}/documents",
                $headers,
                [
                    'documentId' => 'created',
                    'data' => ['shape' => $this->shape()],
                ],
                false,
            );
            $this->assertSame(201, $created['headers']['status-code']);
            $this->assertShape($created['body']);

            for ($read = 0; $read < 2; $read++) {
                $fetched = $this->client->call(
                    Client::METHOD_GET,
                    "/documentsdb/{$databaseId}/collections/{$collectionId}/documents/created",
                    $headers,
                    decode: false,
                );
                $this->assertSame(200, $fetched['headers']['status-code']);
                $this->assertShape($fetched['body']);
            }

            $updated = $this->client->call(
                Client::METHOD_PATCH,
                "/documentsdb/{$databaseId}/collections/{$collectionId}/documents/created",
                $headers,
                ['data' => \json_encode(['shape' => $this->shape()], JSON_THROW_ON_ERROR)],
                false,
            );
            $this->assertSame(200, $updated['headers']['status-code']);
            $this->assertShape($updated['body']);

            $upserted = $this->client->call(
                Client::METHOD_PUT,
                "/documentsdb/{$databaseId}/collections/{$collectionId}/documents/upserted",
                $headers,
                ['data' => ['shape' => $this->shape()]],
                false,
            );
            $this->assertContains($upserted['headers']['status-code'], [200, 201]);
            $this->assertShape($upserted['body']);

            $bulkCreated = $this->client->call(
                Client::METHOD_POST,
                "/documentsdb/{$databaseId}/collections/{$collectionId}/documents",
                $headers,
                ['documents' => [\json_encode(['$id' => 'bulk-created', 'shape' => $this->shape()], JSON_THROW_ON_ERROR)]],
                false,
            );
            $this->assertSame(201, $bulkCreated['headers']['status-code']);
            $this->assertShape($bulkCreated['body'], true);

            $bulkUpdated = $this->client->call(
                Client::METHOD_PATCH,
                "/documentsdb/{$databaseId}/collections/{$collectionId}/documents",
                $headers,
                ['data' => \json_encode(['shape' => $this->shape()], JSON_THROW_ON_ERROR)],
                false,
            );
            $this->assertSame(200, $bulkUpdated['headers']['status-code']);
            $this->assertShape($bulkUpdated['body'], true);

            $bulkUpserted = $this->client->call(
                Client::METHOD_PUT,
                "/documentsdb/{$databaseId}/collections/{$collectionId}/documents",
                $headers,
                ['documents' => [['$id' => 'bulk-upserted', 'shape' => $this->shape()]]],
                false,
            );
            $this->assertContains($bulkUpserted['headers']['status-code'], [200, 201]);
            $this->assertShape($bulkUpserted['body'], true);
        } finally {
            $this->client->call(Client::METHOD_DELETE, "/documentsdb/{$databaseId}", $headers);
        }
    }

    /**
     * @return array<string, mixed>
     */
    private function shape(): array
    {
        return [
            'empty' => new \stdClass(),
            'nested' => ['empty' => new \stdClass()],
            'list' => [new \stdClass(), ['x' => 1]],
            'emptyArray' => [],
        ];
    }

    private function assertShape(string $body, bool $bulk = false): void
    {
        $decoded = \json_decode($body, flags: JSON_THROW_ON_ERROR);
        if ($bulk) {
            $decoded = $decoded->documents[0];
        }
        $shape = $decoded->shape;

        $this->assertInstanceOf(\stdClass::class, $shape->empty);
        $this->assertInstanceOf(\stdClass::class, $shape->nested->empty);
        $this->assertInstanceOf(\stdClass::class, $shape->list[0]);
        $this->assertSame(1, $shape->list[1]->x);
        $this->assertSame([], $shape->emptyArray);
    }
}
