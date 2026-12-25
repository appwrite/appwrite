<?php

declare(strict_types=1);

namespace Tests\E2E\Services\VectorsDB;

use PHPUnit\Framework\Attributes\Depends;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Database;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Query\Schema\IndexType;
use Utopia\System\System;

final class VectorsDBCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;
    use VectorsDBBase;

    public function testListDatabases(): array
    {
        $db1 = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::custom('first'),
            'name' => 'Test 1',
        ]);
        $this->assertEquals(201, $db1['headers']['status-code']);
        $this->assertEquals('Test 1', $db1['body']['name']);
        $this->assertEquals('vectorsdb', $db1['body']['type']);
        // Validate database response model fields on create
        $this->assertArrayHasKey('$id', $db1['body']);
        $this->assertArrayHasKey('$createdAt', $db1['body']);
        $this->assertArrayHasKey('$updatedAt', $db1['body']);
        $this->assertArrayHasKey('enabled', $db1['body']);

        $db2 = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::custom('second'),
            'name' => 'Test 2',
        ]);
        $this->assertEquals(201, $db2['headers']['status-code']);
        $this->assertEquals('Test 2', $db2['body']['name']);
        $this->assertEquals('vectorsdb', $db2['body']['type']);

        $list = $this->client->call(Client::METHOD_GET, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertIsInt($list['body']['total']);
        $this->assertGreaterThanOrEqual(2, $list['body']['total']);
        $this->assertIsArray($list['body']['databases']);
        $this->assertArrayHasKey('$id', $list['body']['databases'][0]);
        $this->assertArrayHasKey('name', $list['body']['databases'][0]);
        $this->assertArrayHasKey('type', $list['body']['databases'][0]);

        return ['databaseId' => $db1['body']['$id']];
    }

    #[Depends('testListDatabases')]
    public function testGetDatabase(array $data): array
    {
        $databaseId = $data['databaseId'];
        $res = $this->client->call(Client::METHOD_GET, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $res['headers']['status-code']);
        $this->assertEquals($databaseId, $res['body']['$id']);
        $this->assertEquals('Test 1', $res['body']['name']);
        $this->assertEquals('vectorsdb', $res['body']['type']);
        return ['databaseId' => $databaseId];
    }

    #[Depends('testListDatabases')]
    public function testUpdateDatabase(array $data): array
    {
        $databaseId = $data['databaseId'];
        $res = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test 1 Updated',
        ]);
        $this->assertEquals(200, $res['headers']['status-code']);
        $this->assertEquals('Test 1 Updated', $res['body']['name']);
        $this->assertEquals('vectorsdb', $res['body']['type']);
        return ['databaseId' => $databaseId];
    }

    #[Depends('testListDatabases')]
    public function testDeleteDatabase(array $data): void
    {
        $databaseId = $data['databaseId'];
        $del = $this->client->call(Client::METHOD_DELETE, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(204, $del['headers']['status-code']);
        $this->assertEquals("", $del['body']);

        $get = $this->client->call(Client::METHOD_GET, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(404, $get['headers']['status-code']);
    }

    public function testCollectionsCRUD(): array
    {
        // Create database for collections tests
        $database = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Collections DB',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        // Create two collections
        $col1 = $this->client->call(Client::METHOD_POST, '/vectorsdb/' . $databaseId . '/collections', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test 1',
            'collectionId' => Id::custom('first'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
            'dimension' => 3,
        ]);
        $this->assertEquals(201, $col1['headers']['status-code']);
        // Validate collection response model on create
        $this->assertArrayHasKey('$id', $col1['body']);
        $this->assertArrayHasKey('$createdAt', $col1['body']);
        $this->assertArrayHasKey('$updatedAt', $col1['body']);
        $this->assertArrayHasKey('enabled', $col1['body']);
        $this->assertArrayHasKey('documentSecurity', $col1['body']);
        $this->assertArrayHasKey('dimension', $col1['body']);

        $col2 = $this->client->call(Client::METHOD_POST, '/vectorsdb/' . $databaseId . '/collections', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test 2',
            'collectionId' => Id::custom('second'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
            'dimension' => 3,
        ]);
        $this->assertEquals(201, $col2['headers']['status-code']);
        $this->assertArrayHasKey('$id', $col2['body']);
        $this->assertArrayHasKey('$createdAt', $col2['body']);
        $this->assertArrayHasKey('$updatedAt', $col2['body']);

        // List collections
        $list = $this->client->call(Client::METHOD_GET, '/vectorsdb/' . $databaseId . '/collections', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertIsInt($list['body']['total']);
        $this->assertGreaterThanOrEqual(2, $list['body']['total']);
        $this->assertIsArray($list['body']['collections']);
        $this->assertArrayHasKey('$id', $list['body']['collections'][0]);
        $this->assertArrayHasKey('name', $list['body']['collections'][0]);
        $this->assertArrayHasKey('dimension', $list['body']['collections'][0]);

        // Get collection
        $get = $this->client->call(Client::METHOD_GET, '/vectorsdb/' . $databaseId . '/collections/' . $col1['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals($col1['body']['$id'], $get['body']['$id']);
        $this->assertEquals('Test 1', $get['body']['name']);
        $this->assertEquals(3, $get['body']['dimension']);

        // Update collection (name only)
        $upd = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId . '/collections/' . $col1['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test 1 Updated',
        ]);
        $this->assertEquals(200, $upd['headers']['status-code']);
        $this->assertEquals('Test 1 Updated', $upd['body']['name']);
        $this->assertArrayHasKey('$updatedAt', $upd['body']);

        // Delete collection
        $del = $this->client->call(Client::METHOD_DELETE, '/vectorsdb/' . $databaseId . '/collections/' . $col2['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(204, $del['headers']['status-code']);
        $this->assertEquals("", $del['body']);

        return [
            'databaseId' => $databaseId,
            'collectionId' => $col1['body']['$id'],
        ];
    }

    #[Depends('testCollectionsCRUD')]
    public function testUpdateCollectionMore(array $data): array
    {
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Update collection name and dimensions
        $upd = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId . '/collections/' . $collectionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test 1 Renamed',
            'dimension' => 4,
        ]);
        $this->assertEquals(200, $upd['headers']['status-code']);
        $this->assertEquals('Test 1 Renamed', $upd['body']['name']);
        $this->assertEquals(4, $upd['body']['dimension']);

        // Read back to confirm
        $get = $this->client->call(Client::METHOD_GET, '/vectorsdb/' . $databaseId . '/collections/' . $collectionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals('Test 1 Renamed', $get['body']['name']);
        $this->assertEquals(4, $get['body']['dimension']);

        return $data;
    }

    #[Depends('testCollectionsCRUD')]
    public function testUpdateCollectionEnabledFlag(array $data): array
    {
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Disable collection
        $disable = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId . '/collections/' . $collectionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Updated',
            'enabled' => false,
        ]);
        $this->assertEquals(200, $disable['headers']['status-code']);
        $this->assertFalse($disable['body']['enabled']);

        // An explicit null keeps the collection disabled rather than resetting it to the param default
        $keep = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId . '/collections/' . $collectionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Updated',
            'enabled' => null,
        ]);
        $this->assertSame(200, $keep['headers']['status-code']);
        $this->assertFalse($keep['body']['enabled']);

        // Omitting the flag, as a rename does, keeps it too
        $rename = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId . '/collections/' . $collectionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Updated',
        ]);
        $this->assertSame(200, $rename['headers']['status-code']);
        $this->assertFalse($rename['body']['enabled']);
        $this->assertTrue($rename['body']['documentSecurity']);

        // Re-enable collection
        $enable = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId . '/collections/' . $collectionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Updated',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $enable['headers']['status-code']);
        $this->assertTrue($enable['body']['enabled']);

        return $data;
    }

    public function testUpdateDatabaseNameAndEnabled(): void
    {
        // Create isolated database for this test to avoid ordering conflicts
        $create = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Update DB',
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $databaseId = $create['body']['$id'];

        // Update name
        $rename = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test DB Renamed',
        ]);
        $this->assertEquals(200, $rename['headers']['status-code']);
        $this->assertEquals('Test DB Renamed', $rename['body']['name']);

        // Toggle enabled off then on
        $disable = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test DB Renamed',
            'enabled' => false,
        ]);
        $this->assertEquals(200, $disable['headers']['status-code']);
        $this->assertFalse($disable['body']['enabled']);

        $enable = $this->client->call(Client::METHOD_PUT, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => 'Test DB Renamed',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $enable['headers']['status-code']);
        $this->assertTrue($enable['body']['enabled']);

        // Cleanup
        $del = $this->client->call(Client::METHOD_DELETE, '/vectorsdb/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(204, $del['headers']['status-code']);
    }

    #[Depends('testCollectionsCRUD')]
    public function testRecreateIndex(array $data): void
    {
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Create a new index variant
        $create = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'embedding_euclidean_v2',
            'type' => IndexType::HnswEuclidean->value,
            'attributes' => ['embeddings']
        ]);
        $this->assertEquals(202, $create['headers']['status-code']);

        // Ensure it exists
        $get = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes/embedding_euclidean_v2", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals('embedding_euclidean_v2', $get['body']['key']);

        // Delete it
        $del = $this->client->call(Client::METHOD_DELETE, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes/embedding_euclidean_v2", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(204, $del['headers']['status-code']);
    }

    #[Depends('testCollectionsCRUD')]
    public function testIndexesCRUD(array $data): void
    {
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Create indexes
        $eu = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'embedding_euclidean',
            'type' => IndexType::HnswEuclidean->value,
            'attributes' => ['embeddings']
        ]);
        $this->assertEquals(202, $eu['headers']['status-code']);

        $dot = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'embedding_dot',
            'type' => IndexType::HnswDot->value,
            'attributes' => ['embeddings']
        ]);
        $this->assertEquals(202, $dot['headers']['status-code']);

        $cos = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'embedding_cosine',
            'type' => IndexType::HnswCosine->value,
            'attributes' => ['embeddings']
        ]);
        $this->assertEquals(202, $cos['headers']['status-code']);

        // List indexes
        $list = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertIsArray($list['body']['indexes']);
        $keys = array_map(fn ($i) => $i['key'], $list['body']['indexes']);
        $this->assertContains('embedding_euclidean', $keys);
        $this->assertContains('embedding_dot', $keys);
        $this->assertContains('embedding_cosine', $keys);

        // Get index by key
        $get = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes/embedding_euclidean", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals('embedding_euclidean', $get['body']['key']);
        $this->assertEquals(IndexType::HnswEuclidean->value, $get['body']['type']);

        // Delete index
        $del = $this->client->call(Client::METHOD_DELETE, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes/embedding_dot", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(204, $del['headers']['status-code']);
        sleep(4);
        // Ensure it's gone
        $getMissing = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/indexes/embedding_dot", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(404, $getMissing['headers']['status-code']);
    }

    public function testBulkCreate(): array
    {
        // Setup: create isolated database and collection
        $db = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'BulkDBCreate'
        ]);
        $this->assertEquals(201, $db['headers']['status-code']);
        $databaseId = $db['body']['$id'];

        $col = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'collectionId' => Id::unique(),
            'name' => 'BulkColCreate',
            'documentSecurity' => true,
            'dimension' => 3,
            'permissions' => [Permission::read(Role::any())]
        ]);
        $this->assertEquals(201, $col['headers']['status-code']);
        $collectionId = $col['body']['$id'];

        $docs = [
            [
                'embeddings' => [1.0, 0.0, 0.0],
                'metadata' => ['group' => 'bulkA'],
                '$permissions' => [Permission::read(Role::any())]
            ],
            [
                'embeddings' => [0.0, 1.0, 0.0],
                'metadata' => ['group' => 'bulkB'],
                '$permissions' => [Permission::read(Role::any())]
            ],
        ];

        $res = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documents' => $docs
        ]);

        $this->assertEquals(201, $res['headers']['status-code']);
        $this->assertIsInt($res['body']['total'] ?? 0);
        $this->assertGreaterThanOrEqual(2, $res['body']['total']);
        $this->assertIsArray($res['body']['documents']);
        $this->assertCount(2, $res['body']['documents']);

        $ids = array_map(fn ($d) => $d['$id'], $res['body']['documents']);
        $this->assertNotEmpty($ids[0]);
        $this->assertNotEmpty($ids[1]);

        // Fetch and validate persisted data via GET
        foreach ($ids as $i => $id) {
            $get = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$id}", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]);
            $this->assertEquals(200, $get['headers']['status-code']);
            $this->assertEquals($id, $get['body']['$id']);
            $this->assertIsArray($get['body']['embeddings']);
            $this->assertCount(3, $get['body']['embeddings']);
            $this->assertArrayHasKey('group', $get['body']['metadata']);
        }

        return [ 'databaseId' => $databaseId, 'collectionId' => $collectionId, 'bulkIds' => $ids ];
    }

    public function testCreateTextEmbeddingsSuccessAndErrors(): void
    {
        // Setup new database and collection
        $db = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'EmbedDB',
        ]);
        $this->assertEquals(201, $db['headers']['status-code']);
        $databaseId = $db['body']['$id'];

        $col = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'collectionId' => Id::unique(),
            'name' => 'EmbedCol',
            'documentSecurity' => true,
            'dimension' => 3,
            'permissions' => [Permission::read(Role::any())]
        ]);
        $this->assertEquals(201, $col['headers']['status-code']);
        $collectionId = $col['body']['$id'];

        // Success: two embeddings
        $this->assertEventually(function () {
            $ok = $this->client->call(Client::METHOD_POST, "/embeddings/text", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ], [
                'model' => 'nomic-embed-text',
                'texts' => [
                    'hello world',
                    'second sentence',
                ],
            ]);
            $this->assertEquals(200, $ok['headers']['status-code']);
            $this->assertIsInt($ok['body']['total'] ?? 0);
            $this->assertEquals(2, $ok['body']['total']);
            $this->assertIsArray($ok['body']['embeddings']);
            $this->assertCount(2, $ok['body']['embeddings']);
            foreach ($ok['body']['embeddings'] as $embed) {
                $this->assertIsString($embed['model']);
                $this->assertIsInt($embed['dimension']);
                $this->assertIsArray($embed['embedding']);
                $this->assertGreaterThan(0, count($embed['embedding']));
                $this->assertArrayHasKey('error', $embed);
            }
        }, 3000, 100);

        // Error: missing texts payload
        $missingTexts = $this->client->call(Client::METHOD_POST, "/embeddings/text", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], []);
        $this->assertEquals(400, $missingTexts['headers']['status-code']);

        // Error: invalid texts item type (must be strings)
        $invalidItem = $this->client->call(Client::METHOD_POST, "/embeddings/text", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'model' => 'nomic-embed-text',
            'texts' => [
                'valid text',
                123, // invalid, not a string
            ],
        ]);
        $this->assertEquals(400, $invalidItem['headers']['status-code']);

        // Error: unknown embedding model
        $unknownModel = $this->client->call(Client::METHOD_POST, "/embeddings/text", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'model' => 'nonexistent-model',
            'texts' => ['hello'],
        ]);
        $this->assertEquals(400, $unknownModel['headers']['status-code']);

        // Error: unsupported embedding model (only nomic-embed-text and all-minilm are allowed)
        $unsupportedModel = $this->client->call(Client::METHOD_POST, "/embeddings/text", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'model' => 'embedding-gemma',
            'texts' => ['hello'],
        ]);
        $this->assertEquals(400, $unsupportedModel['headers']['status-code']);

        // Error: blank texts, alone or next to valid text
        foreach ([[' '], ["\n\t"], ["\u{00A0}"], ["\u{200B}"], ["\u{3000}"], ['hello world', ' ']] as $texts) {
            $blank = $this->client->call(Client::METHOD_POST, '/embeddings/text', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ], [
                'texts' => $texts,
            ]);
            $this->assertSame(400, $blank['headers']['status-code']);
        }

        // Error: a text over the token limit of the model
        $tooLong = $this->client->call(Client::METHOD_POST, '/embeddings/text', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'texts' => ['hello world', \str_repeat('word ', 3000)],
        ]);
        $this->assertSame(400, $tooLong['headers']['status-code']);
        $this->assertSame('general_embedding_text_too_long', $tooLong['body']['type']);
        $this->assertStringContainsString('Text at index 1 has', (string) $tooLong['body']['message']);

        // Error: every text fails, as the stack loads only nomic-embed-text
        $unavailable = $this->client->call(Client::METHOD_POST, '/embeddings/text', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'model' => 'all-minilm',
            'texts' => ['hello'],
        ]);
        $this->assertSame(503, $unavailable['headers']['status-code']);
        $this->assertSame('general_embedding_unavailable', $unavailable['body']['type']);
    }

    /**
     * A real nomic-embed-text embedding is 768-dimensional. Serialized into a
     * vectorCosine query it runs well past the previous 4096 per-query character
     * limit, so this exercises the raised MAX_VECTOR_QUERY_LENGTH cap end to end:
     * generate a 768-dim embedding via /embeddings/text, store it as a document,
     * then query it back with a same-sized embedding.
     */
    public function testDocumentNomicEmbeddingRoundTrip(): void
    {
        $db = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'NomicDB',
        ]);
        $this->assertEquals(201, $db['headers']['status-code']);
        $databaseId = $db['body']['$id'];

        $col = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'collectionId' => Id::unique(),
            'name' => 'NomicCol',
            'documentSecurity' => true,
            'dimension' => 768, // nomic-embed-text output size
            'permissions' => [Permission::read(Role::any())]
        ]);
        $this->assertEquals(201, $col['headers']['status-code']);
        $this->assertEquals(768, $col['body']['dimension']);
        $collectionId = $col['body']['$id'];

        // Generate two real 768-dim embeddings: one to store, one to query with.
        $embeddings = null;
        $this->assertEventually(function () use (&$embeddings) {
            $res = $this->client->call(Client::METHOD_POST, "/embeddings/text", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ], [
                'model' => 'nomic-embed-text',
                'texts' => [
                    'the quick brown fox jumps over the lazy dog',
                    'a fast auburn fox leaps above a sleepy hound',
                ],
            ]);
            $this->assertEquals(200, $res['headers']['status-code']);
            $this->assertEquals(2, $res['body']['total']);
            foreach ($res['body']['embeddings'] as $embed) {
                $this->assertSame('', $embed['error']);
                $this->assertEquals(768, $embed['dimension']);
                $this->assertCount(768, $embed['embedding']);
            }
            $embeddings = $res['body']['embeddings'];
        }, 3000, 100);

        $stored = $embeddings[0]['embedding'];
        $queryVector = $embeddings[1]['embedding'];

        $doc = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documentId' => Id::unique(),
            'data' => [
                'embeddings' => $stored,
                'metadata' => ['model' => 'nomic-embed-text', 'dimension' => 768],
            ],
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertEquals(201, $doc['headers']['status-code']);
        $documentId = $doc['body']['$id'];

        // The serialized 768-dim query must exceed the previous 4096 cap; this is
        // what makes MAX_VECTOR_QUERY_LENGTH necessary for real embeddings.
        $queryString = Query::vectorCosine('embeddings', $queryVector)->toString();
        $this->assertGreaterThan(4096, \strlen($queryString));

        $results = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'queries' => [
                $queryString,
                Query::limit(1)->toString(),
            ],
        ]);
        $this->assertEquals(200, $results['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $results['body']['total']);
        $this->assertEquals($documentId, $results['body']['documents'][0]['$id']);
    }

    public function testBulkUpsert(): void
    {
        // Setup fresh db/collection
        $db = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [ 'databaseId' => Id::unique(), 'name' => 'BulkDBUpsert' ]);
        $this->assertEquals(201, $db['headers']['status-code']);
        $databaseId = $db['body']['$id'];

        $col = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'collectionId' => Id::unique(),
            'name' => 'BulkColUpsert',
            'documentSecurity' => true,
            'dimension' => 3,
            'permissions' => [Permission::read(Role::any())]
        ]);
        $this->assertEquals(201, $col['headers']['status-code']);
        $collectionId = $col['body']['$id'];

        $docs = [
            [
                'embeddings' => [0.5, 0.5, 0.0],
                'metadata' => ['group' => 'bulkA', 'updated' => true],
                '$permissions' => [Permission::read(Role::any())]
            ],
            [
                'embeddings' => [0.2, 0.8, 0.0],
                'metadata' => ['group' => 'bulkB', 'updated' => true],
                '$permissions' => [Permission::read(Role::any())]
            ],
        ];

        $res = $this->client->call(Client::METHOD_PUT, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documents' => $docs
        ]);

        $this->assertEquals(200, $res['headers']['status-code']);
        $this->assertIsArray($res['body']['documents']);
        $this->assertCount(2, $res['body']['documents']);
        $this->assertTrue($res['body']['documents'][0]['metadata']['updated']);
        $this->assertTrue($res['body']['documents'][1]['metadata']['updated']);

        // Fetch and validate updated content
        $ids = array_map(fn ($d) => $d['$id'], $res['body']['documents']);
        foreach ($ids as $id) {
            $get = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$id}", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]);
            $this->assertEquals(200, $get['headers']['status-code']);
            $this->assertTrue($get['body']['metadata']['updated']);
        }

        // Perform another bulk upsert to mutate the same documents
        $docs2 = [
            [ 'embeddings' => [0.6, 0.4, 0.0], 'metadata' => ['updatedAgain' => true] ],
            [ 'embeddings' => [0.3, 0.7, 0.0], 'metadata' => ['updatedAgain' => true] ],
        ];
        $res2 = $this->client->call(Client::METHOD_PUT, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documents' => $docs2
        ]);
        $this->assertEquals(200, $res2['headers']['status-code']);
        $this->assertIsArray($res2['body']['documents']);
        $this->assertCount(2, $res2['body']['documents']);

        // Fetch again and assert second update persisted
        $ids2 = array_map(fn ($d) => $d['$id'], $res2['body']['documents']);
        foreach ($ids2 as $id) {
            $get2 = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$id}", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]);
            $this->assertEquals(200, $get2['headers']['status-code']);
            $this->assertTrue($get2['body']['metadata']['updatedAgain']);
        }
    }

    public function testBulkUpdate(): void
    {
        // Setup: create db/collection and two docs
        $db = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [ 'databaseId' => Id::unique(), 'name' => 'BulkDBUpdate' ]);
        $this->assertEquals(201, $db['headers']['status-code']);
        $databaseId = $db['body']['$id'];

        $col = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'collectionId' => Id::unique(),
            'name' => 'BulkColUpdate',
            'documentSecurity' => true,
            'dimension' => 3,
            'permissions' => [Permission::read(Role::any())]
        ]);
        $this->assertEquals(201, $col['headers']['status-code']);
        $collectionId = $col['body']['$id'];

        $seed = $this->client->call(Client::METHOD_PUT, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documents' => [
                ['embeddings' => [1.0,0.0,0.0], 'metadata' => ['seed' => 1], '$permissions' => [Permission::read(Role::any())]],
                ['embeddings' => [0.0,1.0,0.0], 'metadata' => ['seed' => 2], '$permissions' => [Permission::read(Role::any())]]
            ]
        ]);
        $this->assertEquals(200, $seed['headers']['status-code']);
        $ids = array_map(fn ($d) => $d['$id'], $seed['body']['documents']);

        $res = $this->client->call(Client::METHOD_PATCH, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'data' => [ 'metadata' => ['bulkUpdated' => true] ],
            'queries' => [
                \Utopia\Database\Query::equal('$id', $ids)->toString()
            ]
        ]);

        $this->assertEquals(200, $res['headers']['status-code']);
        $this->assertIsArray($res['body']['documents']);
        $this->assertCount(2, $res['body']['documents']);
        foreach ($res['body']['documents'] as $doc) {
            $this->assertTrue($doc['metadata']['bulkUpdated']);
        }

        // Fetch by IDs and assert update persisted
        foreach ($ids as $id) {
            $get = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$id}", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]);
            $this->assertEquals(200, $get['headers']['status-code']);
            $this->assertTrue($get['body']['metadata']['bulkUpdated']);
        }
    }

    public function testBulkDelete(): void
    {
        // Setup: create db/collection and two docs
        $db = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [ 'databaseId' => Id::unique(), 'name' => 'BulkDBDelete' ]);
        $this->assertEquals(201, $db['headers']['status-code']);
        $databaseId = $db['body']['$id'];

        $col = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'collectionId' => Id::unique(),
            'name' => 'BulkColDelete',
            'documentSecurity' => true,
            'dimension' => 3,
            'permissions' => [Permission::read(Role::any())]
        ]);
        $this->assertEquals(201, $col['headers']['status-code']);
        $collectionId = $col['body']['$id'];

        $seed = $this->client->call(Client::METHOD_PUT, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documents' => [
                ['embeddings' => [1.0,0.0,0.0], 'metadata' => ['seed' => 1], '$permissions' => [Permission::read(Role::any())]],
                ['embeddings' => [0.0,1.0,0.0], 'metadata' => ['seed' => 2], '$permissions' => [Permission::read(Role::any())]]
            ]
        ]);
        $this->assertEquals(200, $seed['headers']['status-code']);
        $ids = array_map(fn ($d) => $d['$id'], $seed['body']['documents']);

        $res = $this->client->call(Client::METHOD_DELETE, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'queries' => [
                \Utopia\Database\Query::equal('$id', $ids)->toString()
            ]
        ]);
        $this->assertEquals(200, $res['headers']['status-code']);
        $this->assertIsInt($res['body']['total'] ?? 0);
        $this->assertGreaterThanOrEqual(2, $res['body']['total']);

        // Ensure they are deleted
        foreach ($ids as $id) {
            $get = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$id}", [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]);
            $this->assertEquals(404, $get['headers']['status-code']);
        }
    }

    public function testCustomTimestamps(): void
    {
        // Setup: create database and collection
        $db = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'TimestampTestDB'
        ]);
        $this->assertEquals(201, $db['headers']['status-code']);
        $databaseId = $db['body']['$id'];

        $col = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'collectionId' => Id::unique(),
            'name' => 'TimestampTestCollection',
            'documentSecurity' => true,
            'dimension' => 1536,
            'permissions' => [Permission::read(Role::any())]
        ]);
        $this->assertEquals(201, $col['headers']['status-code']);
        $collectionId = $col['body']['$id'];

        // Test: Create document with custom timestamps using PUT (upsert)
        $customCreatedAt = '1970-01-01T00:00:00.000+00:00';
        $customUpdatedAt = '1970-01-01T00:00:00.000+00:00';
        $vector = array_fill(0, 1536, 0.0);
        $vector[0] = 1.0;
        $documentId = Id::unique();

        $doc = $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documentId' => $documentId,
            'data' => [
                '$createdAt' => $customCreatedAt,
                '$updatedAt' => $customUpdatedAt,
                'embeddings' => $vector,
                'metadata' => ['test' => 'custom_timestamps']
            ]
        ]);

        $this->assertEquals(201, $doc['headers']['status-code']);
        $documentId = $doc['body']['$id'];
        $this->assertNotEmpty($documentId);

        // Verify timestamps were set correctly
        $this->assertEquals($customCreatedAt, $doc['body']['$createdAt'], 'CreatedAt should match custom timestamp');
        $this->assertEquals($customUpdatedAt, $doc['body']['$updatedAt'], 'UpdatedAt should match custom timestamp');

        // Fetch document and verify timestamps persist
        $fetched = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$documentId}", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertEquals($customCreatedAt, $fetched['body']['$createdAt'], 'CreatedAt should persist after fetch');
        $this->assertEquals($customUpdatedAt, $fetched['body']['$updatedAt'], 'UpdatedAt should persist after fetch');

        // Test: Update document with new custom timestamps
        $newCustomUpdatedAt = '2000-01-01T12:00:00.000+00:00';
        $vector2 = array_fill(0, 1536, 0.0);
        $vector2[1] = 1.0;

        $updated = $this->client->call(Client::METHOD_PUT, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$documentId}", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'data' => [
                '$createdAt' => $customCreatedAt, // Keep original createdAt
                '$updatedAt' => $newCustomUpdatedAt, // Update updatedAt
                'embeddings' => $vector2,
                'metadata' => ['test' => 'updated_timestamps']
            ]
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals($customCreatedAt, $updated['body']['$createdAt'], 'CreatedAt should remain unchanged');
        $this->assertEquals($newCustomUpdatedAt, $updated['body']['$updatedAt'], 'UpdatedAt should be updated to new custom timestamp');

        // Final verification
        $final = $this->client->call(Client::METHOD_GET, "/vectorsdb/{$databaseId}/collections/{$collectionId}/documents/{$documentId}", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $final['headers']['status-code']);
        $this->assertEquals($customCreatedAt, $final['body']['$createdAt'], 'CreatedAt should persist through updates');
        $this->assertEquals($newCustomUpdatedAt, $final['body']['$updatedAt'], 'UpdatedAt should reflect the latest custom timestamp');
    }

    public function testTransactionsOfOtherDatabasesAreNotFound(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $database = $this->client->call(Client::METHOD_POST, '/vectorsdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Transactions',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $collections = '/vectorsdb/' . $database['body']['$id'] . '/collections';
        $collection = $this->client->call(Client::METHOD_POST, $collections, $headers, [
            'collectionId' => Id::unique(),
            'name' => 'Transactions',
            'dimension' => 3,
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $documents = $collections . '/' . $collection['body']['$id'] . '/documents';
        $original = ['embeddings' => [1.0, 0.0, 0.0], 'metadata' => ['name' => 'original']];
        $changed = ['embeddings' => [0.0, 1.0, 0.0], 'metadata' => ['name' => 'staged']];
        $document = $this->client->call(Client::METHOD_POST, $documents, $headers, ['documentId' => 'first', 'data' => $original]);
        $this->assertSame(201, $document['headers']['status-code']);

        foreach (['/databases/transactions', '/tablesdb/transactions', '/documentsdb/transactions'] as $path) {
            $transaction = $this->client->call(Client::METHOD_POST, $path, $headers);
            $this->assertSame(201, $transaction['headers']['status-code']);
            $transactionId = $transaction['body']['$id'];
            $staged = ['transactionId' => $transactionId];

            foreach ([
                [Client::METHOD_GET, $documents, $staged],
                [Client::METHOD_GET, "$documents/first", $staged],
                [Client::METHOD_POST, $documents, $staged + ['documentId' => 'second', 'data' => $changed]],
                [Client::METHOD_PATCH, "$documents/first", $staged + ['data' => $changed]],
                [Client::METHOD_PUT, "$documents/first", $staged + ['data' => $changed]],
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
        $this->assertSame('original', $unchanged['body']['metadata']['name']);

        // Its own transaction can be deleted.
        $transaction = $this->client->call(Client::METHOD_POST, '/vectorsdb/transactions', $headers);
        $this->assertSame(201, $transaction['headers']['status-code']);
        $own = '/vectorsdb/transactions/' . $transaction['body']['$id'];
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
        $database = $this->client->call(Client::METHOD_POST, '/vectorsdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Counted',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];
        $collection = $this->client->call(Client::METHOD_POST, "/vectorsdb/$databaseId/collections", $headers, [
            'collectionId' => 'counted',
            'name' => 'Counted',
            'dimension' => 3,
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
            $transaction = $this->client->call(Client::METHOD_POST, '/vectorsdb/transactions', $headers);
            $this->assertSame(201, $transaction['headers']['status-code']);
            $url = '/vectorsdb/transactions/' . $transaction['body']['$id'];
            $create = fn (string $id): array => [
                'action' => 'create',
                'databaseId' => $databaseId,
                'collectionId' => 'counted',
                'documentId' => $id,
                'data' => ['embeddings' => [1.0, 0.0, 0.0], 'metadata' => ['name' => $id]],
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
                'metrics' => ['vectorsdb.databases.operations.writes'],
                'queries' => [Query::equal('resourceId', [$databaseId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(2, (int) \array_sum(\array_column($response['body']['metrics'][0]['points'], 'value')));
        }, 60_000, 500);
    }
}
