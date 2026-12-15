<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Realtime;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;
use Tests\E2E\Services\Functions\FunctionsBase;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\System\System;
use WebSocket\Client as WebSocketClient;
use WebSocket\ConnectionException;
use WebSocket\TimeoutException;

final class RealtimeConsoleClientTest extends Scope
{
    use FunctionsBase;
    use RealtimeBase;
    use ProjectCustom;
    use SideConsole;

    /**
     * Helper to create database + collection with a string attribute.
     * Used by tests that need an existing collection setup.
     */
    protected function createCollectionWithAttribute(): array
    {
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        $actors = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $actorsId = $actors['body']['$id'];

        // Create attribute and wait for it to be available
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        // Wait for attribute to be available
        $this->assertEventually(function () use ($databaseId, $actorsId) {
            $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals(200, $attribute['headers']['status-code']);
            $this->assertEquals('available', $attribute['body']['status']);
        }, 120000, 500);

        return ['actorsId' => $actorsId, 'databaseId' => $databaseId];
    }

    /**
     * Helper to create database + table with a string column (for TablesDB).
     */
    protected function createTableWithAttribute(): array
    {
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'databaseId' => Id::unique(),
            'name' => 'Actors Tables DB',
        ]);

        $this->assertEquals(201, $database['headers']['status-code'], 'Database creation failed: ' . json_encode($database['body']));
        $databaseId = $database['body']['$id'];

        $actors = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'tableId' => Id::unique(),
            'name' => 'Actors',
        ]);

        $this->assertEquals(201, $actors['headers']['status-code'], 'Table creation failed: ' . json_encode($actors['body']));
        $actorsId = $actors['body']['$id'];

        // Create column and wait for it to be available
        $column = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/columns/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $column['headers']['status-code'], 'Column creation failed: ' . json_encode($column['body']));

        // Wait for column to be available
        $this->assertEventually(function () use ($databaseId, $actorsId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/columns/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertEquals('available', $column['body']['status']);
        }, 120000, 500);

        return ['actorsId' => $actorsId, 'databaseId' => $databaseId];
    }

    /**
     * Helper to create collection with attribute and index.
     */
    protected function createCollectionWithIndex(): array
    {
        $data = $this->createCollectionWithAttribute();

        $indexResponse = $this->client->call(Client::METHOD_POST, '/databases/' . $data['databaseId'] . '/collections/' . $data['actorsId'] . '/indexes', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'key_name',
            'type' => 'key',
            'attributes' => ['name'],
        ]);

        $this->assertEquals(202, $indexResponse['headers']['status-code'], 'Index creation failed: ' . json_encode($indexResponse['body']));

        // Wait for index to be available
        $this->assertEventually(function () use ($data) {
            $index = $this->client->call(Client::METHOD_GET, '/databases/' . $data['databaseId'] . '/collections/' . $data['actorsId'] . '/indexes/key_name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals(200, $index['headers']['status-code'], 'Index polling returned ' . $index['headers']['status-code'] . ': ' . json_encode($index['body'] ?? ''));
            $this->assertEquals('available', $index['body']['status']);
        }, 120000, 500);

        return $data;
    }

    /**
     * Helper to create table with attribute and index.
     */
    protected function createTableWithIndex(): array
    {
        $data = $this->createTableWithAttribute();

        $indexResponse = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $data['databaseId'] . '/tables/' . $data['actorsId'] . '/indexes', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'key_name',
            'type' => 'key',
            'columns' => ['name'],
        ]);

        $this->assertEquals(202, $indexResponse['headers']['status-code'], 'Index creation failed: ' . json_encode($indexResponse['body']));

        // Wait for index to be available
        $this->assertEventually(function () use ($data) {
            $index = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $data['databaseId'] . '/tables/' . $data['actorsId'] . '/indexes/key_name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals(200, $index['headers']['status-code'], 'Index polling returned ' . $index['headers']['status-code'] . ': ' . json_encode($index['body'] ?? ''));
            $this->assertEquals('available', $index['body']['status']);
        }, 120000, 500);

        return $data;
    }

    public function testConnectionPlatform(): void
    {
        $session = $this->getRoot()['session'];

        /**
         * Test for SUCCESS
         */
        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $session,
        ], 'console');
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        $client->close();

        // Realtime reads the same origin settings as the API, so the API domain is a console origin.
        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://' . System::getEnv('_APP_DOMAIN'),
            'cookie' => 'a_session_console=' . $session,
        ], 'console');
        $response = json_decode($client->receive(), true);

        $this->assertSame('connected', $response['type']);

        $client->close();

        /**
         * Test for FAILURE
         */
        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://appwrite.unknown',
            'cookie' => 'a_session_console=' . $session,
        ], 'console');
        $payload = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $payload);
        $this->assertArrayHasKey('data', $payload);
        $this->assertEquals('error', $payload['type']);
        $this->assertEquals(1008, $payload['data']['code']);
        $this->assertStringStartsWith('Invalid Origin', $payload['data']['message']);

        // The server closes the socket right after the error frame; the next read
        // returns as soon as that happens instead of waiting out the read timeout.
        try {
            $client->receive();
        } catch (ConnectionException) {
            // Socket closed by the server
        }
        $this->assertFalse($client->isConnected());
    }

    public function testManualAuthentication(): void
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';

        /**
         * Test for SUCCESS
         */
        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost'
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('account', $response['data']['channels']);

        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => [
                'session' => $session
            ]
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('response', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals('authentication', $response['data']['to']);
        $this->assertTrue($response['data']['success']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        /**
         * Test for FAILURE
         */
        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => [
                'session' => 'invalid_session'
            ]
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Session is not valid.', $response['data']['message']);

        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => []
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Payload is not valid. Session is required', $response['data']['message']);

        $client->send(\json_encode([
            'type' => 'unknown',
            'data' => [
                'session' => 'invalid_session'
            ]
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Message type is not valid.', $response['data']['message']);

        $client->send(\json_encode([
            'test' => '123',
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Message format is not valid.', $response['data']['message']);


        $client->close();
    }

    public function testAttributesCollectionsAPI(): void
    {
        /**
         * Create database and collection BEFORE opening WebSocket
         * to avoid their creation events interfering with attribute events.
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        $actors = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $actorsId = $actors['body']['$id'];

        $projectId = 'console';

        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        /**
         * Test Attributes
         */
        $name = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $projectId = $this->getProject()['$id'];

        $this->assertEquals(202, $name['headers']['status-code']);
        $this->assertEquals('name', $name['body']['key']);
        $this->assertEquals('string', $name['body']['type']);
        $this->assertEquals(256, $name['body']['size']);
        $this->assertTrue($name['body']['required']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('processing', $response['data']['payload']['status']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('available', $response['data']['payload']['status']);

        $client->close();
    }

    public function testAttributesTablesAPI(): void
    {
        /**
         * Create database and table BEFORE opening WebSocket
         * to avoid their creation events interfering with column events.
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        $actors = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'tableId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $actorsId = $actors['body']['$id'];

        $projectId = 'console';

        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        /**
         * Test Attributes
         */
        $name = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/columns/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $projectId = $this->getProject()['$id'];

        $this->assertEquals(202, $name['headers']['status-code']);
        $this->assertEquals('name', $name['body']['key']);
        $this->assertEquals('string', $name['body']['type']);
        $this->assertEquals(256, $name['body']['size']);
        $this->assertTrue($name['body']['required']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('processing', $response['data']['payload']['status']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('available', $response['data']['payload']['status']);

        $client->close();
    }

    public function testIndexesCollectionAPI(): void
    {
        $data = $this->createCollectionWithAttribute();
        $projectId = 'console';
        $actorsId = $data['actorsId'];
        $databaseId = $data['databaseId'];
        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        /**
         * Test Indexes
         */
        $index = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/indexes', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'key_name',
            'type' => 'key',
            'attributes' => [
                'name',
            ],
        ]);

        $this->assertEquals(202, $index['headers']['status-code']);

        $projectId = $this->getProject()['$id'];

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.collections.{$actorsId}.indexes.*.create", $message['data']['events'] ?? [], true)
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('processing', $response['data']['payload']['status']);

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.collections.{$actorsId}.indexes.*.update", $message['data']['events'] ?? [], true)
                && ($message['data']['payload']['status'] ?? null) === 'available'
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('available', $response['data']['payload']['status']);

        $client->close();
    }

    public function testIndexesTablesAPI(): void
    {
        $data = $this->createTableWithAttribute();
        $projectId = 'console';
        $actorsId = $data['actorsId'];
        $databaseId = $data['databaseId'];
        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId, null, 10);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        /**
         * Test Indexes
         */
        $index = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/indexes', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'key_name',
            'type' => 'key',
            'columns' => [
                'name',
            ],
        ]);

        $this->assertEquals(202, $index['headers']['status-code']);

        $projectId = $this->getProject()['$id'];

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.tables.{$actorsId}.indexes.*.create", $message['data']['events'] ?? [], true)
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('processing', $response['data']['payload']['status']);

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.tables.{$actorsId}.indexes.*.update", $message['data']['events'] ?? [], true)
                && ($message['data']['payload']['status'] ?? null) === 'available'
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('available', $response['data']['payload']['status']);

        $client->close();
    }

    public function testDeleteIndexCollectionsAPI(): void
    {
        $data = $this->createCollectionWithIndex();
        $actorsId = $data['actorsId'];
        $projectId = 'console';
        $databaseId = $data['databaseId'];

        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        $projectId = $this->getProject()['$id'];

        /**
         * Test Delete Index
         */
        $indexKey = 'key_name';
        $attribute = $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $actorsId . '/indexes/' . $indexKey, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $attribute['headers']['status-code']);

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.collections.{$actorsId}.indexes.*.update", $message['data']['events'] ?? [], true)
                && ($message['data']['payload']['status'] ?? null) === 'deleting'
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /** Delete index generates two events. One from the API and one from the database worker */
        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.collections.{$actorsId}.indexes.*.delete", $message['data']['events'] ?? [], true)
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $client->close();
    }

    public function testDeleteIndexTablesAPI(): void
    {
        $data = $this->createTableWithIndex();
        $projectId = 'console';
        $actorsId = $data['actorsId'];
        $databaseId = $data['databaseId'];

        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        $projectId = $this->getProject()['$id'];

        /**
         * Test Delete Index
         */
        $indexKey = 'key_name';
        $attribute = $this->client->call(Client::METHOD_DELETE, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/indexes/' . $indexKey, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $attribute['headers']['status-code']);

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.tables.{$actorsId}.indexes.*.update", $message['data']['events'] ?? [], true)
                && ($message['data']['payload']['status'] ?? null) === 'deleting'
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /** Delete index generates two events. One from the API and one from the database worker */
        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.tables.{$actorsId}.indexes.*.delete", $message['data']['events'] ?? [], true)
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.indexes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $client->close();
    }

    public function testDeleteAttributeCollectionsAPI(): void
    {
        $data = $this->createCollectionWithAttribute();
        $projectId = 'console';
        $actorsId = $data['actorsId'];
        $databaseId = $data['databaseId'];

        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        $attributeKey = 'name';
        $projectId = $this->getProject()['$id'];

        /**
         * Test Delete Attribute
         */
        $attribute = $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $data['actorsId'] . '/attributes/' . $attributeKey, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $attribute['headers']['status-code']);
        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.collections.{$actorsId}.attributes.*.update", $message['data']['events'] ?? [], true)
                && ($message['data']['payload']['status'] ?? null) === 'deleting'
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.collections.{$actorsId}.attributes.*.delete", $message['data']['events'] ?? [], true)
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.attributes.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $client->close();
    }

    public function testDeleteAttributeTablesAPI(): void
    {
        $data = $this->createTableWithAttribute();
        $projectId = 'console';
        $actorsId = $data['actorsId'];
        $databaseId = $data['databaseId'];

        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId, null, 10);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        $attributeKey = 'name';
        $projectId = $this->getProject()['$id'];

        /**
         * Test Delete Attribute
         */
        $attribute = $this->client->call(Client::METHOD_DELETE, '/tablesdb/' . $databaseId . '/tables/' . $data['actorsId'] . '/columns/' . $attributeKey, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $attribute['headers']['status-code']);
        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.tables.{$actorsId}.columns.*.update", $message['data']['events'] ?? [], true)
                && ($message['data']['payload']['status'] ?? null) === 'deleting'
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array("databases.{$databaseId}.tables.{$actorsId}.columns.*.delete", $message['data']['events'] ?? [], true)
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*.columns.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $client->close();
    }

    public function testPing()
    {
        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], 'console', null, 10);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('connected', $response['type']);

        $pong = $this->client->call(Client::METHOD_GET, '/ping', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $pong['headers']['status-code']);
        $this->assertEquals('Pong!', $pong['body']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$this->getProject()['$id']}", $response['data']['channels']);
        $this->assertContains("projects.{$this->getProject()['$id']}.ping", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertArrayHasKey('pingCount', $response['data']['payload']);
        $this->assertArrayHasKey('pingedAt', $response['data']['payload']);
        $this->assertEquals(1, $response['data']['payload']['pingCount']);

        $client->close();
    }

    public function testCreateDeployment()
    {
        $response1 = $this->client->call(Client::METHOD_POST, '/functions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'functionId' => Id::unique(),
            'name' => 'Test',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'events' => [
                'users.*.create',
                'users.*.delete',
            ],
            'schedule' => '0 0 1 1 *',
            'timeout' => 10
        ]);

        $this->assertEquals(201, $response1['headers']['status-code']);

        $functionId = $response1['body']['$id'];
        $this->assertNotEmpty($functionId);

        $projectId = 'console';

        $client = $this->getWebsocket(['console'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $projectId, null, 30);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);

        /**
         * Test Create Deployment
         */
        $projectId = $this->getProject()['$id'];
        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);

        $deploymentId = $deployment['body']['$id'];
        $this->assertNotEmpty($deploymentId);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertEquals("waiting", $response['data']['payload']['status']);
        $this->assertContains("functions.{$functionId}.deployments.{$deploymentId}.create", $response['data']['events']);

        // Consume the build lifecycle updates. The status model is
        // waiting → building → ready/failed (the jobs backend has no intermediate
        // "processing" phase and may interleave extra update events), so assert
        // the meaningful milestones tolerantly rather than a fixed positional
        // sequence: the build reaches "building" with an accumulating log, then
        // a terminal "ready" carrying the build metadata. Consecutive updates
        // may carry unchanged (even still-empty) logs when triggered by a
        // non-log attribute change, so logs are only required to never shrink;
        // the terminal assertions below guarantee they eventually streamed.
        $sawBuilding = false;
        $sawFailed = false;
        $logsShrank = false;
        $previousBuildLogs = null;

        $response = $this->receiveUntilEvent(
            $client,
            function (array $message) use ($functionId, $deploymentId, &$sawBuilding, &$sawFailed, &$logsShrank, &$previousBuildLogs): bool {
                $events = $message['data']['events'] ?? [];
                if (!\in_array("functions.{$functionId}.deployments.{$deploymentId}.update", $events, true)) {
                    return false; // Unrelated project-scoped frame; keep polling.
                }

                $payload = $message['data']['payload'] ?? [];
                $status = $payload['status'] ?? null;

                if ($status === 'failed') {
                    $sawFailed = true;
                    return true; // Stop; the assertion below surfaces the failure.
                }

                if ($status === 'building') {
                    $sawBuilding = true;
                    if ($previousBuildLogs !== null && \strlen((string) ($payload['buildLogs'] ?? '')) < \strlen($previousBuildLogs)) {
                        $logsShrank = true;
                    }
                    $previousBuildLogs = (string) ($payload['buildLogs'] ?? '');
                }

                return $status === 'ready'
                    && \is_int($payload['buildDuration'] ?? null)
                    && $payload['buildDuration'] >= 0
                    && !empty($payload['buildEndedAt']);
            },
            120000
        );

        $payload = $response['data']['payload'];

        $this->assertContains("functions.{$functionId}.deployments.{$deploymentId}.update", $response['data']['events']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$projectId}", $response['data']['channels']);
        $this->assertArrayHasKey('buildLogs', $payload);
        $this->assertFalse($sawFailed, 'Deployment build failed. Last payload: ' . \json_encode($payload));
        $this->assertFalse($logsShrank, 'Build logs must never shrink between deployment updates.');
        $this->assertTrue($sawBuilding);
        $this->assertNotEmpty($payload['buildStartedAt']);
        $this->assertNotEmpty($payload['buildPath']);
        $this->assertNotEmpty($payload['buildSize']);
        $this->assertNotEmpty($payload['totalSize']);
        $this->assertNotEmpty($payload['buildLogs']);

        $client->close();
    }

    public function testAdminModeRequiresProjectAccess(): void
    {
        $rootHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];

        $team = $this->createTeamFixture($rootHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Realtime Admin Mode',
        ]);
        $this->assertSame(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        $projectId = $this->createOrganizationProject($rootHeaders, $teamId);
        $otherProjectId = $this->createOrganizationProject($rootHeaders, $teamId);

        $member = $this->createConsoleAccount();
        $this->addOrganizationMember($rootHeaders, $teamId, $member, ['project-' . $otherProjectId . '-developer']);

        $stranger = $this->createConsoleAccount();

        /**
         * Test for SUCCESS
         */
        $client = $this->getAdminWebsocket($projectId, $this->getRoot()['session'], ['account']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        // A project user sharing the console user's ID is a different identity.
        $rootId = $this->getRoot()['$id'];
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ], [
            'userId' => $rootId,
            'email' => \uniqid('collision-', true) . '@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        while (true) {
            try {
                $frame = \json_decode($client->receive(), true);
            } catch (TimeoutException) {
                break;
            }

            $this->assertNotContains('users.' . $rootId . '.create', $frame['data']['events'] ?? [], 'An admin connection received a project user\'s account event.');
        }
        $client->close();

        $client = $this->getAdminWebsocket($otherProjectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        $client->close();

        /**
         * Test for FAILURE
         */
        $client = $this->getAdminWebsocket($projectId, $stranger['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type']);
        $this->assertSame(401, $response['data']['code']);
        $this->receiveUntilClosed($client);

        $client = $this->getAdminWebsocket($projectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type']);
        $this->assertSame(404, $response['data']['code']);
        $this->receiveUntilClosed($client);
    }

    public function testAdminModeRequiresConsoleOrigin(): void
    {
        $projectId = $this->getProject()['$id'];
        $hostname = 'realtime-admin-' . \uniqid() . '.example.com';

        $platform = $this->client->call(Client::METHOD_POST, '/project/platforms/web', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'platformId' => Id::unique(),
            'name' => $hostname,
            'hostname' => $hostname,
        ]);
        $this->assertSame(201, $platform['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $client = $this->getAdminWebsocket($projectId, $this->getRoot()['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        $client->close();

        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://' . $hostname,
        ], $projectId);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        $client->close();

        /**
         * Test for FAILURE
         */
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://' . $hostname,
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin',
        ], $projectId);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type']);
        $this->assertSame(1008, $response['data']['code']);
        $this->assertStringStartsWith('Invalid Origin', $response['data']['message']);
        $this->receiveUntilClosed($client);
    }

    public function testAdminModeEndsWithConsoleAccess(): void
    {
        $rootHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];

        $team = $this->createTeamFixture($rootHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Realtime Admin Revocation',
        ]);
        $this->assertSame(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];
        $projectId = $this->createOrganizationProject($rootHeaders, $teamId);

        $adminHeaders = \array_merge($rootHeaders, [
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ]);
        $database = $this->client->call(Client::METHOD_POST, '/databases', $adminHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'Revocation',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $database['body']['$id'] . '/collections', $adminHeaders, [
            'collectionId' => Id::unique(),
            'name' => 'Revocation',
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $collectionPath = '/databases/' . $database['body']['$id'] . '/collections/' . $collection['body']['$id'];
        $attribute = $this->client->call(Client::METHOD_POST, $collectionPath . '/attributes/string', $adminHeaders, [
            'key' => 'name',
            'size' => 32,
            'required' => false,
        ]);
        $this->assertSame(202, $attribute['headers']['status-code']);
        $this->assertEventually(function () use ($collectionPath, $adminHeaders): void {
            $attribute = $this->client->call(Client::METHOD_GET, $collectionPath . '/attributes/name', $adminHeaders);
            $this->assertSame('available', $attribute['body']['status']);
        }, 30000, 250);

        $member = $this->createConsoleAccount();
        $this->addOrganizationMember($rootHeaders, $teamId, $member, ['developer']);
        $otherSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'email' => $member['email'],
            'password' => 'password',
        ]);
        $this->assertSame(201, $otherSession['headers']['status-code']);

        $client = $this->getAdminWebsocket($projectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        /**
         * Test for SUCCESS
         */
        // Ending another of the member's sessions leaves this connection open.
        $logout = $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $otherSession['cookies']['a_session_console'],
        ]);
        $this->assertSame(204, $logout['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_POST, $collectionPath . '/documents', $adminHeaders, [
            'documentId' => Id::unique(),
            'data' => ['name' => 'Revocation'],
        ]);
        $this->assertSame(201, $document['headers']['status-code']);
        $this->receiveUntilEvent($client, fn (array $frame): bool => ($frame['type'] ?? '') === 'event'
            && \in_array('databases.*.collections.*.documents.*.create', $frame['data']['events'] ?? [], true), 10000);

        /**
         * Test for FAILURE
         */
        // Signing out of the console session the connection was opened with ends it.
        $logout = $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $member['session'],
        ]);
        $this->assertSame(204, $logout['headers']['status-code']);

        $frames = $this->receiveUntilClosed($client);
        $this->assertSame('error', \end($frames)['type'] ?? null);

        // Leaving the organization ends the connection too.
        $member = $this->createConsoleAccount();
        $this->addOrganizationMember($rootHeaders, $teamId, $member, ['owner']);

        $client = $this->getAdminWebsocket($projectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        $memberships = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships', $rootHeaders);
        $this->assertSame(200, $memberships['headers']['status-code']);
        $membership = \array_find($memberships['body']['memberships'], fn (array $membership): bool => $membership['userEmail'] === $member['email']);
        $this->assertNotNull($membership);

        $removal = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId . '/memberships/' . $membership['$id'], $rootHeaders);
        $this->assertSame(204, $removal['headers']['status-code']);

        $frames = $this->receiveUntilClosed($client);
        $this->assertSame('error', \end($frames)['type'] ?? null);

        // A project session cannot take over the connection, which would keep its admin roles.
        $member = $this->createConsoleAccount();
        $this->addOrganizationMember($rootHeaders, $teamId, $member, ['owner']);

        $email = \uniqid('realtime-project-', true) . '@localhost.test';
        $user = $this->client->call(Client::METHOD_POST, '/users', $adminHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $client = $this->getAdminWebsocket($projectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => ['session' => $session['cookies']['a_session_' . $projectId]],
        ]));
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type']);
        $this->assertStringContainsString('admin-mode', (string) $response['data']['message']);

        // Moving the project to another organization ends the connection.
        $otherTeam = $this->createTeamFixture($rootHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Realtime Admin Transfer',
        ]);
        $this->assertSame(200, $otherTeam['headers']['status-code']);

        $transfer = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', $rootHeaders, [
            'teamId' => $otherTeam['body']['$id'],
        ]);
        $this->assertSame(200, $transfer['headers']['status-code']);

        $frames = $this->receiveUntilClosed($client);
        $this->assertSame('error', \end($frames)['type'] ?? null);

        // A blocked console user keeps their sessions, but not the connection.
        $member = $this->createConsoleAccount();
        $this->addOrganizationMember($rootHeaders, $otherTeam['body']['$id'], $member, ['owner']);

        $client = $this->getAdminWebsocket($projectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        $block = $this->client->call(Client::METHOD_PATCH, '/account/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $member['session'],
        ]);
        $this->assertSame(200, $block['headers']['status-code']);

        $frames = $this->receiveUntilClosed($client);
        $this->assertSame('error', \end($frames)['type'] ?? null);
    }

    public function testAdminModeEndsWithOrganizationDeletion(): void
    {
        $rootHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];

        $team = $this->createTeamFixture($rootHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Realtime Admin Deletion',
        ]);
        $this->assertSame(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];
        $projectId = $this->createOrganizationProject($rootHeaders, $teamId);

        $member = $this->createConsoleAccount();
        $this->addOrganizationMember($rootHeaders, $teamId, $member, ['owner']);

        /**
         * Test for SUCCESS
         */
        $client = $this->getAdminWebsocket($projectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        /**
         * Test for FAILURE
         */
        // Deleting the organization ends its members' admin-mode connections.
        $deletion = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId, $rootHeaders);
        $this->assertSame(204, $deletion['headers']['status-code']);

        $frames = $this->receiveUntilClosed($client);
        $this->assertSame('error', \end($frames)['type'] ?? null);
    }

    public function testAdminModeEndsWithRoleChange(): void
    {
        $rootHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];

        $team = $this->createTeamFixture($rootHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Realtime Admin Role Change',
        ]);
        $this->assertSame(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];
        $projectId = $this->createOrganizationProject($rootHeaders, $teamId);

        $member = $this->createConsoleAccount();
        $this->addOrganizationMember($rootHeaders, $teamId, $member, ['owner']);

        $memberships = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships', $rootHeaders);
        $this->assertSame(200, $memberships['headers']['status-code']);
        $membership = \array_find($memberships['body']['memberships'], fn (array $membership): bool => $membership['userEmail'] === $member['email']);
        $this->assertNotNull($membership);

        /**
         * Test for SUCCESS
         */
        $client = $this->getAdminWebsocket($projectId, $member['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        /**
         * Test for FAILURE
         */
        // The connection's roles came from the membership, so changing them ends it.
        $update = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $membership['$id'], $rootHeaders, [
            'roles' => ['developer'],
        ]);
        $this->assertSame(200, $update['headers']['status-code']);

        $frames = $this->receiveUntilClosed($client);
        $this->assertSame('error', \end($frames)['type'] ?? null);
    }

    public function testAdminModeReauthenticationDropsAdminRoles(): void
    {
        $user = $this->getUser();

        $client = $this->getAdminWebsocket($this->getProject()['$id'], $this->getRoot()['session']);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);

        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => [
                'session' => $user['session'],
            ],
        ]));
        $response = \json_decode($client->receive(), true);

        // Refusing the switch also keeps the admin roles from a project session.
        if ($response['type'] === 'error') {
            $this->assertSame(1003, $response['data']['code']);
            $client->close();
            return;
        }

        $this->assertSame('response', $response['type']);
        $this->assertTrue($response['data']['success']);
        $this->assertSame($user['$id'], $response['data']['user']['$id']);

        /**
         * Test for SUCCESS
         */
        $client->send(\json_encode([
            'type' => 'presence',
            'data' => [
                'status' => 'online',
                'permissions' => [
                    Permission::read(Role::user($user['$id'])),
                    Permission::update(Role::user($user['$id'])),
                    Permission::delete(Role::user($user['$id'])),
                ],
            ],
        ]));
        $response = \json_decode($client->receive(), true);
        $this->assertSame('response', $response['type']);
        $this->assertSame('presence', $response['data']['to']);

        /**
         * Test for FAILURE
         */
        // Only a privileged role may share a presence with a role it does not hold.
        $client->send(\json_encode([
            'type' => 'presence',
            'data' => [
                'status' => 'online',
                'permissions' => [Permission::read(Role::user(Id::unique()))],
            ],
        ]));
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type']);
        $this->assertSame(401, $response['data']['code']);
        $this->assertStringStartsWith('Permissions must be one of', $response['data']['message']);

        $client->close();
    }

    private function getAdminWebsocket(string $projectId, string $session, array $channels = ['documents']): WebSocketClient
    {
        return $this->getWebsocket($channels, [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $session,
            'x-appwrite-mode' => 'admin',
        ], $projectId);
    }

    private function createOrganizationProject(array $headers, string $teamId): string
    {
        $project = $this->client->call(Client::METHOD_POST, '/projects', $headers, [
            'projectId' => Id::unique(),
            'region' => System::getEnv('_APP_REGION', 'default'),
            'name' => 'Realtime Admin Mode',
            'teamId' => $teamId,
        ]);
        $this->assertSame(201, $project['headers']['status-code']);

        return $project['body']['$id'];
    }

    /**
     * @return array{email: string, session: string}
     */
    private function createConsoleAccount(): array
    {
        $email = \uniqid('realtime-', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ];

        $account = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Realtime Member',
        ]);
        $this->assertSame(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        return [
            'email' => $email,
            'session' => $session['cookies']['a_session_console'],
        ];
    }

    private function addOrganizationMember(array $headers, string $teamId, array $member, array $roles): void
    {
        $email = $member['email'];
        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $headers, [
            'email' => $email,
            'roles' => $roles,
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $membership['headers']['status-code']);

        $invite = $this->getLastEmailByAddress($email, function (array $email): void {
            $this->assertStringContainsString('/join-us', (string) ($email['html'] ?? ''));
        });
        $tokens = $this->extractQueryParamsFromEmailLink($invite['html']);

        // Signed in, as accepting signed out claims the unverified account and revokes its session
        $confirm = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $membership['body']['$id'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $member['session'],
        ], [
            'userId' => $tokens['userId'],
            'secret' => $tokens['secret'],
        ]);
        $this->assertSame(200, $confirm['headers']['status-code']);
    }

    /**
     * A function execution is read-scoped to user:{id}, and its realtime event
     * is also published to the `console` subscription tree. On the console tree
     * `user:{id}` names a console account, so a console account registered with
     * the victim project user's id must NOT receive the execution (logs/errors
     * included). The triggering project user still receives it on their own
     * project tree.
     */
    public function testExecutionDoesNotLeakToCollidingConsoleUser(): void
    {
        $projectId = $this->getProject()['$id'];
        $collideId = 'collide' . \bin2hex(\random_bytes(6));
        $password = 'password-' . \uniqid();

        // Victim: a project user with a chosen id, who will run the execution.
        $pUser = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], ['userId' => $collideId, 'email' => $collideId . '@project.test', 'password' => $password, 'name' => 'Victim']);
        $this->assertEquals(201, $pUser['headers']['status-code']);

        $pSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], ['email' => $collideId . '@project.test', 'password' => $password]);
        $this->assertEquals(201, $pSession['headers']['status-code']);
        $pCookie = 'a_session_' . $projectId . '=' . $pSession['cookies']['a_session_' . $projectId];

        // Attacker: a console account claiming the SAME id.
        $cUser = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], ['userId' => $collideId, 'email' => $collideId . '@console.test', 'password' => $password, 'name' => 'Attacker']);
        $this->assertEquals(201, $cUser['headers']['status-code']);
        $this->assertSame($collideId, $cUser['body']['$id']);

        $cSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], ['email' => $collideId . '@console.test', 'password' => $password]);
        $this->assertEquals(201, $cSession['headers']['status-code']);
        $cCookie = 'a_session_console=' . $cSession['cookies']['a_session_console'];

        // A function the victim can execute.
        $function = $this->client->call(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], ['functionId' => Id::unique(), 'name' => 'Leak repro', 'execute' => ['users'], 'runtime' => 'node-22', 'entrypoint' => 'index.js', 'timeout' => 10]);
        $this->assertEquals(201, $function['headers']['status-code'], 'function: ' . \json_encode($function['body']));
        $functionId = $function['body']['$id'];

        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], ['code' => $this->packageFunction('timeout'), 'activate' => true]);
        $this->assertEquals(202, $deployment['headers']['status-code'], 'fnId=' . $functionId . ' deployment: ' . \json_encode($deployment['body']));
        $deploymentId = $deployment['body']['$id'];

        $this->assertEventually(function () use ($functionId, $deploymentId, $projectId) {
            $d = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals('ready', $d['body']['status'], \json_encode($d['body']));
        }, 240000, 500);

        // Attacker subscribes to the console realtime tree's executions channel.
        $attacker = $this->getWebsocket(
            channels: ['executions'],
            headers: ['origin' => 'http://localhost', 'cookie' => $cCookie],
            projectId: 'console',
            timeout: 3
        );
        $connected = \json_decode($attacker->receive(), true);
        $this->assertEquals('connected', $connected['type']);
        $this->assertSame($collideId, $connected['data']['user']['$id'] ?? null);

        // The legitimate audience: the victim project user, on their own project.
        $legit = $this->getWebsocket(
            channels: ['executions'],
            headers: ['origin' => 'http://localhost', 'cookie' => $pCookie],
            projectId: $projectId,
            timeout: 15
        );
        $this->assertEquals('connected', \json_decode($legit->receive(), true)['type']);

        // Victim triggers an async execution (read-scoped to user:{collideId}).
        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $pCookie,
        ], ['async' => true]);
        $this->assertEquals(202, $execution['headers']['status-code']);
        $executionId = $execution['body']['$id'];

        // Positive control: the triggering project user receives it, proving the
        // event actually fires and is delivered on the project tree.
        $legitEvent = $this->receiveUntilEvent(
            $legit,
            fn (array $m): bool => ($m['type'] ?? null) === 'event'
                && \in_array('executions.' . $executionId, $m['data']['channels'] ?? [], true),
            120000
        );
        $this->assertSame($executionId, $legitEvent['data']['payload']['$id'] ?? null);

        // The event has fired and reached the legitimate subscriber, so if the
        // colliding console account were going to receive it, it would be on
        // the same pub/sub by now. Drain its socket briefly: any execution
        // frame is the cross-project leak.
        $attackerLeak = null;
        $deadline = \microtime(true) + 6;
        while (\microtime(true) < $deadline) {
            try {
                $frame = $attacker->receive();
            } catch (TimeoutException) {
                continue;
            } catch (ConnectionException) {
                break;
            }
            $m = \json_decode($frame, true);
            if (\is_array($m) && ($m['type'] ?? null) === 'event'
                && \in_array('executions.' . $executionId, $m['data']['channels'] ?? [], true)) {
                $attackerLeak = $m;
                break;
            }
        }

        $attacker->close();
        $legit->close();

        $this->assertNull($attackerLeak, 'Cross-project leak: a colliding console account received another project\'s execution: ' . \json_encode($attackerLeak));
    }
}
