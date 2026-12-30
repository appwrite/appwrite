<?php

namespace Tests\E2E\Services\Organization;

use Appwrite\Tests\Async;
use Tests\E2E\Client;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\System\System;

trait OrganizationBase
{
    use Async;

    // =========================================================================
    // Create key tests
    // =========================================================================

    public function testCreateKey(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'My API Key',
            ['users.read', 'users.write'],
            description: 'Used by the nightly backup job.',
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertNotEmpty($key['body']['$id']);
        $this->assertSame('My API Key', $key['body']['name']);
        $this->assertSame('Used by the nightly backup job.', $key['body']['description']);
        $this->assertSame(['users.read', 'users.write'], $key['body']['scopes']);
        $this->assertNotEmpty($key['body']['secret']);
        $this->assertSame('', $key['body']['expire']);
        $this->assertSame('', $key['body']['accessedAt']);
        $this->assertSame([], $key['body']['sdks']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($key['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($key['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getKey($key['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($key['body']['$id'], $get['body']['$id']);
        $this->assertSame('My API Key', $get['body']['name']);
        $this->assertSame('Used by the nightly backup job.', $get['body']['description']);
        $this->assertSame(['users.read', 'users.write'], $get['body']['scopes']);

        // Verify via LIST
        $list = $this->listKeys(null, true);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($list['body']['keys']));

        // Cleanup
        $this->deleteKey($key['body']['$id']);
    }

    public function testCreateKeyWithExpire(): void
    {
        $expire = '2030-01-01T00:00:00.000+00:00';

        $key = $this->createKey(
            Id::unique(),
            'Expiring Key',
            ['users.read'],
            $expire,
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame($expire, $key['body']['expire']);

        // Verify via GET
        $get = $this->getKey($key['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($expire, $get['body']['expire']);

        // Cleanup
        $this->deleteKey($key['body']['$id']);
    }

    public function testCreateKeyWithEmptyScopes(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Empty Scopes Key',
            [],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame([], $key['body']['scopes']);

        // Cleanup
        $this->deleteKey($key['body']['$id']);
    }

    public function testCreateKeyWithNullScopesV22BackwardCompat(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.0',
            // Key creation is denied for key-authorized requests, so always use a console session
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin',
        ];

        $key = $this->client->call(Client::METHOD_POST, $this->keysPath(), $headers, [
            'keyId' => Id::unique(),
            'name' => 'V22 Compat Key',
            'scopes' => null,
        ]);

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame([], $key['body']['scopes']);

        // Cleanup
        $this->deleteKey($key['body']['$id']);
    }

    public function testUpdateKeyWithNullScopesV22BackwardCompat(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'V22 Update Compat Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.0',
        ];
        $headers = array_merge($headers, $this->getHeaders());

        $updated = $this->client->call(Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, $headers, [
            'name' => 'V22 Update Compat Key',
            'scopes' => null,
        ]);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame([], $updated['body']['scopes']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testCreateKeyWithoutAuthentication(): void
    {
        $response = $this->createKey(
            Id::unique(),
            'No Auth Key',
            ['users.read'],
            null,
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateKeyInvalidId(): void
    {
        $key = $this->createKey(
            '!invalid-id!',
            'Invalid ID Key',
            ['users.read'],
        );

        $this->assertSame(400, $key['headers']['status-code']);
    }

    public function testCreateKeyMissingName(): void
    {
        $response = $this->createKey(
            Id::unique(),
            null,
            ['users.read'],
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateKeyInvalidScope(): void
    {
        $response = $this->createKey(
            Id::unique(),
            'Invalid Scope Key',
            ['invalid.scope'],
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateKeyInvalidDescription(): void
    {
        $response = $this->createKey(
            ID::unique(),
            'Invalid Description Key',
            ['users.read'],
            description: \str_repeat('a', 1025),
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testCreateKeyDuplicateId(): void
    {
        $keyId = Id::unique();

        $key = $this->createKey(
            $keyId,
            'Key Dup 1',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);

        // Attempt to create with same ID
        $duplicate = $this->createKey(
            $keyId,
            'Key Dup 2',
            ['users.write'],
        );

        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('key_already_exists', $duplicate['body']['type']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testCreateKeyCustomId(): void
    {
        $customId = 'my-custom-key-id';

        $key = $this->createKey(
            $customId,
            'Custom ID Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame($customId, $key['body']['$id']);

        // Verify via GET
        $get = $this->getKey($customId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($customId, $get['body']['$id']);

        // Cleanup
        $this->deleteKey($customId);
    }

    public function testCreateKeyRequiresSession(): void
    {
        // A request authorized with a standard API key cannot create a key
        $response = $this->client->call(Client::METHOD_POST, $this->keysPath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'keyId' => Id::unique(),
            'name' => 'Key Made By Key',
            'scopes' => ['users.read'],
        ]);

        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame('key_creation_denied', $response['body']['type']);

        // A request authorized with an ephemeral key cannot create a key either
        $ephemeral = $this->createEphemeralKey(['keys.read', 'keys.write'], 900);
        $this->assertSame(201, $ephemeral['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, $this->keysPath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $ephemeral['body']['secret'],
        ], [
            'keyId' => Id::unique(),
            'name' => 'Key Made By Ephemeral Key',
            'scopes' => ['users.read'],
        ]);

        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame('key_creation_denied', $response['body']['type']);
    }

    // =========================================================================
    // Create ephemeral key tests
    // =========================================================================

    public function testCreateEphemeralKey(): void
    {
        $duration = 900;

        $key = $this->createEphemeralKey(
            ['users.read', 'users.write'],
            $duration,
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertNotEmpty($key['body']['$id']);
        $this->assertSame('', $key['body']['name']);
        $this->assertSame(['users.read', 'users.write'], $key['body']['scopes']);
        $this->assertNotEmpty($key['body']['secret']);
        $this->assertStringStartsWith(API_KEY_EPHEMERAL . '_', $key['body']['secret']);
        $this->assertSame([], $key['body']['sdks']);
        $this->assertSame('', $key['body']['accessedAt']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($key['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($key['body']['$updatedAt']));
        $this->assertSame(true, $dateValidator->isValid($key['body']['expire']));

        // The key authenticates requests against the project it was issued for
        $users = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $key['body']['secret'],
        ]);

        $this->assertSame(200, $users['headers']['status-code']);

        $expireDt = new \DateTime($key['body']['expire']);
        $now = new \DateTime();
        $diff = $expireDt->getTimestamp() - $now->getTimestamp();
        $this->assertGreaterThanOrEqual($duration - 10, $diff);
        $this->assertLessThanOrEqual($duration + 10, $diff);
    }

    public function testCreateEphemeralKeyWithDuration(): void
    {
        $duration = 1800;

        $key = $this->createEphemeralKey(
            ['databases.read'],
            $duration,
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame(['databases.read'], $key['body']['scopes']);

        $expireDt = new \DateTime($key['body']['expire']);
        $now = new \DateTime();
        $diff = $expireDt->getTimestamp() - $now->getTimestamp();
        $this->assertGreaterThanOrEqual($duration - 10, $diff);
        $this->assertLessThanOrEqual($duration + 10, $diff);
    }

    public function testCreateEphemeralKeyWithEmptyScopes(): void
    {
        $key = $this->createEphemeralKey(
            [],
            900,
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame([], $key['body']['scopes']);
    }

    public function testCreateEphemeralKeyWithoutAuthentication(): void
    {
        $response = $this->createEphemeralKey(
            ['users.read'],
            900,
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateEphemeralKeyMissingDuration(): void
    {
        $response = $this->createEphemeralKey(
            ['users.read'],
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateEphemeralKeyInvalidScope(): void
    {
        $response = $this->createEphemeralKey(
            ['invalid.scope'],
            900,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateEphemeralKeyInvalidDuration(): void
    {
        $response = $this->createEphemeralKey(
            ['users.read'],
            0,
        );

        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->createEphemeralKey(
            ['users.read'],
            3601,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    // =========================================================================
    // Update key tests
    // =========================================================================

    public function testUpdateKey(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Original Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // Update name, scopes, and expire
        $expire = '2031-06-15T12:00:00.000+00:00';
        $updated = $this->updateKey($keyId, 'Updated Key', ['users.write', 'databases.read'], $expire);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($keyId, $updated['body']['$id']);
        $this->assertSame('Updated Key', $updated['body']['name']);
        $this->assertSame(['users.write', 'databases.read'], $updated['body']['scopes']);
        $this->assertSame($expire, $updated['body']['expire']);

        // Verify update persisted via GET
        $get = $this->getKey($keyId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Updated Key', $get['body']['name']);
        $this->assertSame(['users.write', 'databases.read'], $get['body']['scopes']);
        $this->assertSame($expire, $get['body']['expire']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeyName(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Name Before',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $updated = $this->updateKey($keyId, 'Name After', ['users.read']);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Name After', $updated['body']['name']);
        $this->assertSame(['users.read'], $updated['body']['scopes']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeyScopes(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Scopes Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $updated = $this->updateKey($keyId, 'Scopes Key', ['databases.read', 'databases.write']);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame(['databases.read', 'databases.write'], $updated['body']['scopes']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeyDescription(): void
    {
        $key = $this->createKey(
            ID::unique(),
            'Description Key',
            ['users.read'],
            description: 'Used by the nightly backup job.',
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $updated = $this->updateKey($keyId, 'Description Key Renamed', ['users.read']);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Used by the nightly backup job.', $updated['body']['description']);

        $updated = $this->updateKey($keyId, 'Description Key Renamed', ['users.read'], description: 'Rotated every quarter.');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Rotated every quarter.', $updated['body']['description']);

        $get = $this->getKey($keyId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Rotated every quarter.', $get['body']['description']);

        $updated = $this->updateKey($keyId, 'Description Key Renamed', ['users.read'], description: '');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('', $updated['body']['description']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeySetExpire(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'No Expire Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame('', $key['body']['expire']);
        $keyId = $key['body']['$id'];

        $expire = '2032-12-31T23:59:59.000+00:00';
        $updated = $this->updateKey($keyId, 'No Expire Key', ['users.read'], $expire);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($expire, $updated['body']['expire']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeyRemoveExpire(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Expire Key',
            ['users.read'],
            '2030-01-01T00:00:00.000+00:00',
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // Remove expire by setting to null
        $updated = $this->updateKey($keyId, 'Expire Key', ['users.read'], null);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('', $updated['body']['expire']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeyWithoutAuthentication(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Auth Update Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // Attempt update without authentication
        $response = $this->updateKey($keyId, 'Updated Name', ['users.read'], null, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeyNotFound(): void
    {
        $updated = $this->updateKey('non-existent-id', 'New Name', ['users.read']);

        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('key_not_found', $updated['body']['type']);
    }

    public function testUpdateKeyInvalidScope(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Invalid Scope Update',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $updated = $this->updateKey($keyId, 'Invalid Scope Update', ['invalid.scope']);

        $this->assertSame(400, $updated['headers']['status-code']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testUpdateKeyInvalidDescription(): void
    {
        $key = $this->createKey(
            ID::unique(),
            'Invalid Description Update',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $updated = $this->updateKey($keyId, 'Invalid Description Update', ['users.read'], description: \str_repeat('a', 1025));

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $updated['body']['type']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    // =========================================================================
    // Get key tests
    // =========================================================================

    public function testGetKey(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Get Test Key',
            ['users.read', 'databases.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $get = $this->getKey($keyId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($keyId, $get['body']['$id']);
        $this->assertSame('Get Test Key', $get['body']['name']);
        $this->assertSame('', $get['body']['description']);
        $this->assertSame(['users.read', 'databases.read'], $get['body']['scopes']);
        $this->assertNotEmpty($get['body']['secret']);
        $this->assertSame('', $get['body']['expire']);
        $this->assertSame('', $get['body']['accessedAt']);
        $this->assertSame([], $get['body']['sdks']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($get['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($get['body']['$updatedAt']));

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testGetKeyNotFound(): void
    {
        $get = $this->getKey('non-existent-id');

        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('key_not_found', $get['body']['type']);
    }

    public function testGetKeyWithoutAuthentication(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Auth Get Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // Attempt GET without authentication
        $response = $this->getKey($keyId, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    // =========================================================================
    // List keys tests
    // =========================================================================

    public function testListKeys(): void
    {
        // Create multiple keys
        $key1 = $this->createKey(
            Id::unique(),
            'List Key Alpha',
            ['users.read'],
        );
        $this->assertSame(201, $key1['headers']['status-code']);

        $key2 = $this->createKey(
            Id::unique(),
            'List Key Beta',
            ['databases.read'],
        );
        $this->assertSame(201, $key2['headers']['status-code']);

        $key3 = $this->createKey(
            Id::unique(),
            'List Key Gamma',
            ['users.write'],
        );
        $this->assertSame(201, $key3['headers']['status-code']);

        // List all
        $list = $this->listKeys(null, true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(3, $list['body']['total']);
        $this->assertGreaterThanOrEqual(3, \count($list['body']['keys']));
        $this->assertIsArray($list['body']['keys']);

        // Verify structure of returned keys
        foreach ($list['body']['keys'] as $key) {
            $this->assertArrayHasKey('$id', $key);
            $this->assertArrayHasKey('$createdAt', $key);
            $this->assertArrayHasKey('$updatedAt', $key);
            $this->assertArrayHasKey('name', $key);
            $this->assertArrayHasKey('scopes', $key);
            $this->assertArrayHasKey('secret', $key);
            $this->assertArrayHasKey('expire', $key);
            $this->assertArrayHasKey('accessedAt', $key);
            $this->assertArrayHasKey('sdks', $key);
        }

        // Cleanup
        $this->deleteKey($key1['body']['$id']);
        $this->deleteKey($key2['body']['$id']);
        $this->deleteKey($key3['body']['$id']);
    }

    public function testListKeysWithLimit(): void
    {
        $key1 = $this->createKey(
            Id::unique(),
            'Limit Key 1',
            ['users.read'],
        );
        $this->assertSame(201, $key1['headers']['status-code']);

        $key2 = $this->createKey(
            Id::unique(),
            'Limit Key 2',
            ['users.write'],
        );
        $this->assertSame(201, $key2['headers']['status-code']);

        // List with limit 1
        $list = $this->listKeys([
            Query::limit(1)->toString(),
        ], true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertCount(1, $list['body']['keys']);
        $this->assertGreaterThanOrEqual(2, $list['body']['total']);

        // Cleanup
        $this->deleteKey($key1['body']['$id']);
        $this->deleteKey($key2['body']['$id']);
    }

    public function testListKeysWithoutTotal(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'No Total Key',
            ['users.read'],
        );
        $this->assertSame(201, $key['headers']['status-code']);

        // List with total=false
        $list = $this->listKeys(null, false);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(0, $list['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($list['body']['keys']));

        // Cleanup
        $this->deleteKey($key['body']['$id']);
    }

    public function testListKeysCursorPagination(): void
    {
        $key1 = $this->createKey(
            Id::unique(),
            'Cursor Key 1',
            ['users.read'],
        );
        $this->assertSame(201, $key1['headers']['status-code']);

        $key2 = $this->createKey(
            Id::unique(),
            'Cursor Key 2',
            ['users.write'],
        );
        $this->assertSame(201, $key2['headers']['status-code']);

        // Get first page with limit 1
        $page1 = $this->listKeys([
            Query::limit(1)->toString(),
        ], true);

        $this->assertSame(200, $page1['headers']['status-code']);
        $this->assertCount(1, $page1['body']['keys']);
        $cursorId = $page1['body']['keys'][0]['$id'];

        // Get next page using cursor
        $page2 = $this->listKeys([
            Query::limit(1)->toString(),
            Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
        ], true);

        $this->assertSame(200, $page2['headers']['status-code']);
        $this->assertCount(1, $page2['body']['keys']);
        $this->assertNotEquals($cursorId, $page2['body']['keys'][0]['$id']);

        // Cleanup
        $this->deleteKey($key1['body']['$id']);
        $this->deleteKey($key2['body']['$id']);
    }

    public function testListKeysWithoutAuthentication(): void
    {
        $response = $this->listKeys(null, null, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testListKeysInvalidCursor(): void
    {
        $list = $this->listKeys([
            Query::cursorAfter(new Document(['$id' => 'non-existent-id']))->toString(),
        ], true);

        $this->assertSame(400, $list['headers']['status-code']);
    }

    public function testGetKeySecretRequiresWriteScope(): void
    {
        // Within the writer's grant: its scopes, and it expires before the writer does
        $key = $this->createKey(Id::unique(), 'Secret Test Key', ['users.read'], DateTime::addSeconds(new \DateTime(), 300));
        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $broader = $this->createKey(Id::unique(), 'Broader Secret Test Key', ['users.read', 'users.write'], DateTime::addSeconds(new \DateTime(), 300));
        $this->assertSame(201, $broader['headers']['status-code']);

        $lasting = $this->createKey(Id::unique(), 'Lasting Secret Test Key', ['users.read']);
        $this->assertSame(201, $lasting['headers']['status-code']);

        $reader = $this->createEphemeralKey(['keys.read'], 900);
        $this->assertSame(201, $reader['headers']['status-code']);

        $writer = $this->createEphemeralKey(['keys.read', 'keys.write', 'users.read'], 900);
        $this->assertSame(201, $writer['headers']['status-code']);

        $headers = fn (string $secret) => [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $secret,
        ];

        /**
         * Test for SUCCESS
         */
        $get = $this->client->call(Client::METHOD_GET, $this->keysPath() . '/' . $keyId, $headers($writer['body']['secret']));

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($key['body']['secret'], $get['body']['secret']);

        // The suite's own caller (a console session or a server key) holds keys.write
        $get = $this->getKey($keyId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($key['body']['secret'], $get['body']['secret']);

        $list = $this->listKeys(null, null);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertNotContains('', \array_column($list['body']['keys'], 'secret'));

        /**
         * Test for FAILURE
         */
        $get = $this->client->call(Client::METHOD_GET, $this->keysPath() . '/' . $keyId, $headers($reader['body']['secret']));

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('', $get['body']['secret']);

        $list = $this->client->call(Client::METHOD_GET, $this->keysPath(), $headers($reader['body']['secret']));

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertNotEmpty($list['body']['keys']);
        $this->assertSame([''], \array_unique(\array_column($list['body']['keys'], 'secret')));

        // A writer does not read the secret of a key with a scope it lacks, or of one that outlives it
        foreach ([$broader, $lasting] as $outside) {
            $get = $this->client->call(Client::METHOD_GET, $this->keysPath() . '/' . $outside['body']['$id'], $headers($writer['body']['secret']));

            $this->assertSame(200, $get['headers']['status-code']);
            $this->assertSame('', $get['body']['secret']);
        }

        $list = $this->client->call(Client::METHOD_GET, $this->keysPath(), $headers($writer['body']['secret']));
        $secrets = \array_column($list['body']['keys'], 'secret', '$id');

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame($key['body']['secret'], $secrets[$keyId]);
        $this->assertSame('', $secrets[$broader['body']['$id']]);
        $this->assertSame('', $secrets[$lasting['body']['$id']]);

        // Cleanup
        $this->deleteKey($keyId);
        $this->deleteKey($broader['body']['$id']);
        $this->deleteKey($lasting['body']['$id']);
    }

    /**
     * A key hands out nothing beyond its own grant: no scope it does not hold,
     * no expiry past its own. Otherwise a narrow or expiring key could widen or
     * renew itself through the keys it creates or changes.
     */
    public function testKeysStayWithinTheirCallersGrant(): void
    {
        $delegate = $this->createEphemeralKey(['keys.read', 'keys.write', 'users.read'], 600);
        $this->assertSame(201, $delegate['headers']['status-code']);

        $asDelegate = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $delegate['body']['secret'],
        ];

        $key = $this->createKey(Id::unique(), 'Delegated Key', ['users.read'], DateTime::addSeconds(new \DateTime(), 300));
        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $ephemeral = $this->client->call(Client::METHOD_POST, $this->keysPath() . '/ephemeral', $asDelegate, [
            'scopes' => ['users.read'],
            'duration' => 60,
        ]);
        $this->assertSame(201, $ephemeral['headers']['status-code']);

        $updated = $this->client->call(Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, $asDelegate, [
            'name' => 'Delegated Key',
            'scopes' => ['users.read'],
            'expire' => DateTime::addSeconds(new \DateTime(), 300),
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $refused = [
            'ephemeral key with a scope the caller lacks' => [Client::METHOD_POST, $this->keysPath() . '/ephemeral', ['scopes' => ['users.write'], 'duration' => 60]],
            'ephemeral key that outlives the caller' => [Client::METHOD_POST, $this->keysPath() . '/ephemeral', ['scopes' => ['users.read'], 'duration' => 3600]],
            'key widened past the caller' => [Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, ['name' => 'Delegated Key', 'scopes' => ['users.read', 'users.write']]],
            'key made to never expire' => [Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, ['name' => 'Delegated Key', 'scopes' => ['users.read']]],
            'key made to expire after the caller' => [Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, ['name' => 'Delegated Key', 'scopes' => ['users.read'], 'expire' => DateTime::addSeconds(new \DateTime(), 3600)]],
        ];

        foreach ($refused as $case => [$method, $path, $params]) {
            $response = $this->client->call($method, $path, $asDelegate, $params);
            $this->assertSame(403, $response['headers']['status-code'], $case);
            $this->assertSame('key_creation_denied', $response['body']['type'], $case);
        }

        $unchanged = $this->getKey($keyId);
        $this->assertSame(['users.read'], $unchanged['body']['scopes']);
        $this->assertNotNull($unchanged['body']['expire']);

        // A stored key with keys.write cannot widen itself either
        $writer = $this->createKey(Id::unique(), 'Self Widening Key', ['keys.write', 'users.read']);
        $this->assertSame(201, $writer['headers']['status-code']);

        $widened = $this->client->call(Client::METHOD_PUT, $this->keysPath() . '/' . $writer['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $writer['body']['secret'],
        ], [
            'name' => 'Self Widening Key',
            'scopes' => ['keys.write', 'users.read', 'users.write', 'databases.write'],
        ]);
        $this->assertSame(403, $widened['headers']['status-code']);
        $this->assertSame('key_creation_denied', $widened['body']['type']);
        $this->assertSame(['keys.write', 'users.read'], $this->getKey($writer['body']['$id'])['body']['scopes']);

        // Cleanup
        $this->deleteKey($keyId);
        $this->deleteKey($writer['body']['$id']);
    }

    /**
     * A JWT stands in for its session for minutes. Like it cannot create the next
     * JWT, it cannot create or change keys, or read their secrets.
     */
    public function testKeysRefuseJWTCallers(): void
    {
        $key = $this->createKey(Id::unique(), 'JWT Target Key', ['users.read']);
        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $admin = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-mode' => 'admin',
        ];

        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', array_merge($admin, [
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]));
        $this->assertSame(201, $jwt['headers']['status-code']);

        $asJWT = array_merge($admin, ['x-appwrite-jwt' => $jwt['body']['jwt']]);

        /**
         * Test for SUCCESS
         */
        // The JWT still reads keys, just not their secrets
        $get = $this->client->call(Client::METHOD_GET, $this->keysPath() . '/' . $keyId, $asJWT);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('', $get['body']['secret']);

        $list = $this->client->call(Client::METHOD_GET, $this->keysPath(), $asJWT);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame([''], \array_unique(\array_column($list['body']['keys'], 'secret')));

        /**
         * Test for FAILURE
         */
        $refused = [
            'create' => [Client::METHOD_POST, $this->keysPath(), ['keyId' => Id::unique(), 'name' => 'Key From JWT', 'scopes' => ['users.read']]],
            'ephemeral' => [Client::METHOD_POST, $this->keysPath() . '/ephemeral', ['scopes' => ['users.read'], 'duration' => 60]],
            'update' => [Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, ['name' => 'Key From JWT', 'scopes' => ['users.read']]],
        ];

        foreach ($refused as $case => [$method, $path, $params]) {
            $response = $this->client->call($method, $path, $asJWT, $params);
            $this->assertSame(403, $response['headers']['status-code'], $case);
            $this->assertSame('key_creation_denied', $response['body']['type'], $case);
        }

        // Cleanup
        $this->deleteKey($keyId);
    }

    // =========================================================================
    // Delete key tests
    // =========================================================================

    public function testDeleteKey(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Delete Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // Verify it exists
        $get = $this->getKey($keyId);
        $this->assertSame(200, $get['headers']['status-code']);

        // Delete
        $delete = $this->deleteKey($keyId);
        $this->assertSame(204, $delete['headers']['status-code']);
        $this->assertEmpty($delete['body']);

        // Verify it no longer exists
        $get = $this->getKey($keyId);
        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('key_not_found', $get['body']['type']);
    }

    public function testDeleteKeyNotFound(): void
    {
        $delete = $this->deleteKey('non-existent-id');

        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('key_not_found', $delete['body']['type']);
    }

    public function testDeleteKeyWithoutAuthentication(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Delete Auth Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // Attempt DELETE without authentication
        $response = $this->deleteKey($keyId, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Verify it still exists
        $get = $this->getKey($keyId);
        $this->assertSame(200, $get['headers']['status-code']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testDeleteKeyRemovedFromList(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Delete List Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // Get list count before delete
        $listBefore = $this->listKeys(null, true);
        $this->assertSame(200, $listBefore['headers']['status-code']);
        $countBefore = $listBefore['body']['total'];

        // Delete
        $delete = $this->deleteKey($keyId);
        $this->assertSame(204, $delete['headers']['status-code']);

        // Get list count after delete
        $listAfter = $this->listKeys(null, true);
        $this->assertSame(200, $listAfter['headers']['status-code']);
        $this->assertSame($countBefore - 1, $listAfter['body']['total']);

        // Verify the deleted key is not in the list
        $ids = \array_column($listAfter['body']['keys'], '$id');
        $this->assertNotContains($keyId, $ids);
    }

    public function testDeleteKeyDoubleDelete(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Double Delete Key',
            ['users.read'],
        );

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        // First delete succeeds
        $delete = $this->deleteKey($keyId);
        $this->assertSame(204, $delete['headers']['status-code']);

        // Second delete returns 404
        $delete = $this->deleteKey($keyId);
        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('key_not_found', $delete['body']['type']);
    }

    // =========================================================================
    // Organization scope tests
    // =========================================================================

    public function testListKeysWithOrganizationHeader(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Organization Header Key',
            ['users.read'],
        );
        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $headers = $this->getOrganizationHeaders($this->getTeamId());

        /**
         * Test for SUCCESS
         */
        $list = $this->client->call(Client::METHOD_GET, $this->keysPath(), $headers);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertContains($keyId, \array_column($list['body']['keys'], '$id'));

        $get = $this->client->call(Client::METHOD_GET, $this->keysPath() . '/' . $keyId, $headers);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Organization Header Key', $get['body']['name']);

        $updated = $this->client->call(Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, $headers, [
            'name' => 'Organization Header Key Updated',
            'scopes' => ['users.read', 'users.write'],
        ]);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Organization Header Key Updated', $updated['body']['name']);

        $created = $this->client->call(Client::METHOD_POST, $this->keysPath(), $headers, [
            'keyId' => Id::unique(),
            'name' => 'Organization Header Created Key',
            'scopes' => ['users.read'],
        ]);

        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertNotEmpty($created['body']['secret']);

        $ephemeral = $this->client->call(Client::METHOD_POST, $this->keysPath() . '/ephemeral', $headers, [
            'scopes' => ['users.read'],
            'duration' => 900,
        ]);

        $this->assertSame(201, $ephemeral['headers']['status-code']);
        $this->assertStringStartsWith(API_KEY_EPHEMERAL . '_', $ephemeral['body']['secret']);

        $delete = $this->client->call(Client::METHOD_DELETE, $this->keysPath() . '/' . $created['body']['$id'], $headers);

        $this->assertSame(204, $delete['headers']['status-code']);

        /**
         * Test for FAILURE - missing organization header
         */
        $list = $this->client->call(Client::METHOD_GET, $this->keysPath(), $this->getConsoleHeaders());

        $this->assertSame(401, $list['headers']['status-code']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testListKeysFromOtherOrganization(): void
    {
        $key = $this->createKey(
            Id::unique(),
            'Other Organization Key',
            ['users.read'],
        );
        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $otherTeam = $this->createTeamFixture($this->getConsoleHeaders(), [
            'teamId' => Id::unique(),
            'name' => 'Other Organization',
        ]);
        $this->assertSame(200, $otherTeam['headers']['status-code']);

        $headers = $this->getOrganizationHeaders($otherTeam['body']['$id']);

        /**
         * Test for FAILURE - project belongs to another organization
         */
        $list = $this->client->call(Client::METHOD_GET, $this->keysPath(), $headers);

        $this->assertSame(404, $list['headers']['status-code']);
        $this->assertSame('project_not_found', $list['body']['type']);

        $get = $this->client->call(Client::METHOD_GET, $this->keysPath() . '/' . $keyId, $headers);

        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('project_not_found', $get['body']['type']);

        $delete = $this->client->call(Client::METHOD_DELETE, $this->keysPath() . '/' . $keyId, $headers);

        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('project_not_found', $delete['body']['type']);

        // Verify the key still exists
        $get = $this->getKey($keyId);
        $this->assertSame(200, $get['headers']['status-code']);

        // Cleanup
        $this->deleteKey($keyId);
    }

    public function testListKeysWithSiblingProjectKey(): void
    {
        $sibling = $this->client->call(Client::METHOD_POST, '/projects', $this->getConsoleHeaders(), [
            'projectId' => Id::unique(),
            'name' => 'Sibling Project',
            'teamId' => $this->getTeamId(),
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);
        $this->assertSame(201, $sibling['headers']['status-code']);
        $siblingId = $sibling['body']['$id'];

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        /**
         * Test for SUCCESS - a project key reaches its own project
         */
        $list = $this->client->call(Client::METHOD_GET, $this->keysPath(), $headers);

        $this->assertSame(200, $list['headers']['status-code']);

        /**
         * Test for FAILURE - a project key must not reach a sibling project of the same organization
         */
        $list = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $siblingId . '/keys', $headers);

        $this->assertSame(401, $list['headers']['status-code']);
        $this->assertSame('user_unauthorized', $list['body']['type']);

        // Cleanup
        $delete = $this->client->call(Client::METHOD_DELETE, '/projects/' . $siblingId, $this->getConsoleHeaders());
        $this->assertSame(204, $delete['headers']['status-code']);
    }

    // =========================================================================
    // Helpers
    // =========================================================================

    protected function keysPath(): string
    {
        return '/organization/projects/' . $this->getProject()['$id'] . '/keys';
    }

    protected function getTeamId(): string
    {
        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $this->getProject()['$id'], $this->getConsoleHeaders());

        $this->assertSame(200, $project['headers']['status-code']);

        return $project['body']['teamId'];
    }

    /**
     * Console session headers for the console project.
     */
    protected function getConsoleHeaders(): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];
    }

    /**
     * Console session headers acting on behalf of an organization.
     */
    protected function getOrganizationHeaders(string $teamId): array
    {
        return array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => $teamId,
        ]);
    }

    /**
     * @param array<string>|null $scopes
     */
    protected function createKey(string $keyId, ?string $name, ?array $scopes = null, ?string $expire = null, bool $authenticated = true, ?string $description = null): mixed
    {
        $params = [
            'keyId' => $keyId,
            'scopes' => $scopes,
        ];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($expire !== null) {
            $params['expire'] = $expire;
        }

        if ($description !== null) {
            $params['description'] = $description;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            // Key creation is denied for key-authorized requests, so always use a console session
            $headers = array_merge($headers, [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
                'x-appwrite-mode' => 'admin',
            ]);
        }

        return $this->client->call(Client::METHOD_POST, $this->keysPath(), $headers, $params);
    }

    /**
     * @param array<string>|null $scopes
     */
    protected function updateKey(string $keyId, ?string $name = null, ?array $scopes = null, ?string $expire = null, bool $authenticated = true, ?string $description = null): mixed
    {
        $params = [];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($scopes !== null) {
            $params['scopes'] = $scopes;
        }

        if ($expire !== null) {
            $params['expire'] = $expire;
        }

        if ($description !== null) {
            $params['description'] = $description;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, $this->keysPath() . '/' . $keyId, $headers, $params);
    }

    protected function getKey(string $keyId, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, $this->keysPath() . '/' . $keyId, $headers);
    }

    /**
     * @param array<string>|null $queries
     */
    protected function listKeys(?array $queries, ?bool $total, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, $this->keysPath(), $headers, [
            'queries' => $queries,
            'total' => $total,
        ]);
    }

    protected function deleteKey(string $keyId, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_DELETE, $this->keysPath() . '/' . $keyId, $headers);
    }

    /**
     * @param array<string> $scopes
     */
    protected function createEphemeralKey(array $scopes, ?int $duration = null, bool $authenticated = true): mixed
    {
        $params = [
            'scopes' => $scopes,
        ];

        if ($duration !== null) {
            $params['duration'] = $duration;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, $this->keysPath() . '/ephemeral', $headers, $params);
    }
}
