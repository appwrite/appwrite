<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases;

use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ApiLegacy;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\SchemaPolling;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Support\Databases\DatabasesPermissionsBase;
use Tests\E2E\Traits\DatabasesUrlHelpers;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\RelationshipDeleteAction;
use Utopia\Database\RelationshipType;
use Utopia\Database\Role;

final class DatabasesCustomClientTest extends Scope
{
    use DatabasesBase;
    use ProjectCustom;
    use SideClient;
    use ApiLegacy;
    use DatabasesUrlHelpers;
    use DatabasesPermissionsBase;
    use SchemaPolling;

    public function createGuestCollection(): array
    {
        $database = $this->client->call(Client::METHOD_POST, $this->getDatabaseUrl(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'InvalidDocumentDatabase',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('InvalidDocumentDatabase', $database['body']['name']);

        $databaseId = $database['body']['$id'];
        $publicMovies = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($databaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Movies',
                'permissions' => [
                    Permission::read(Role::any()),
                    Permission::create(Role::any()),
                    Permission::update(Role::any()),
                    Permission::delete(Role::any()),
                ],
            ]
        );
        $privateMovies = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($databaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Movies',
                'permissions' => [],
                $this->getSecurityParam() => true,
            ]
        );

        $publicCollection = ['id' => $publicMovies['body']['$id']];
        $privateCollection = ['id' => $privateMovies['body']['$id']];

        $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $publicCollection['id'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $privateCollection['id'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );

        $this->waitForAttribute($databaseId, $publicCollection['id'], 'title');
        $this->waitForAttribute($databaseId, $privateCollection['id'], 'title');

        return [
            'databaseId' => $databaseId,
            'publicCollectionId' => $publicCollection['id'],
            'privateCollectionId' => $privateCollection['id'],
        ];
    }

    public static function guestPermissionsProvider(): \Iterator
    {
        yield [[Permission::read(Role::any())]];
        yield [[Permission::read(Role::users())]];
        yield [[Permission::update(Role::any()), Permission::delete(Role::any())]];
        yield [[Permission::read(Role::any()), Permission::update(Role::any()), Permission::delete(Role::any())]];
        yield [[Permission::read(Role::users()), Permission::update(Role::users()), Permission::delete(Role::users())]];
        yield [[Permission::read(Role::any()), Permission::update(Role::users()), Permission::delete(Role::users())]];
    }

    #[DataProvider('guestPermissionsProvider')]
    public function testGuestReadDocuments($permissions)
    {
        $data = $this->createGuestCollection();
        $publicCollectionId = $data['publicCollectionId'];
        $privateCollectionId = $data['privateCollectionId'];
        $databaseId = $data['databaseId'];

        $publicResponse = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $publicCollectionId),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
                'permissions' => $permissions,
            ]
        );
        $privateResponse = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $privateCollectionId),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
                'permissions' => $permissions,
            ]
        );

        $this->assertEquals(201, $publicResponse['headers']['status-code']);
        $this->assertEquals(201, $privateResponse['headers']['status-code']);

        $publicDocuments = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $publicCollectionId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]
        );
        $privateDocuments = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $privateCollectionId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]
        );

        $recordKey = $this->getRecordResource();
        $this->assertEquals(1, $publicDocuments['body']['total']);
        $this->assertEquals($permissions, $publicDocuments['body'][$recordKey][0]['$permissions']);

        if (\in_array(Permission::read(Role::any()), $permissions)) {
            $this->assertEquals(1, $privateDocuments['body']['total']);
            $this->assertEquals($permissions, $privateDocuments['body'][$recordKey][0]['$permissions']);
        } else {
            $this->assertEquals(0, $privateDocuments['body']['total']);
        }
    }

    public function testGuestWriteDocument()
    {
        $data = $this->createGuestCollection();
        $publicCollectionId = $data['publicCollectionId'];
        $privateCollectionId = $data['privateCollectionId'];
        $databaseId = $data['databaseId'];

        $publicResponse = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $publicCollectionId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ],
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ]
            ]
        );

        $publicDocumentId = $publicResponse['body']['$id'];
        $this->assertEquals(201, $publicResponse['headers']['status-code']);

        $privateResponse = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $privateCollectionId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ],
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
            ]
        );

        $this->assertEquals(401, $privateResponse['headers']['status-code']);
        $this->assertSame('user_unauthorized', $privateResponse['body']['type']);
        $this->assertSame("No permissions provided for action 'create'", $privateResponse['body']['message'], 'Main reported the collection create check');

        // Create a document in private collection with API key so we can test that update and delete are also not allowed
        $privateResponse = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $privateCollectionId),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
            ]
        );

        $this->assertEquals(201, $privateResponse['headers']['status-code']);
        $privateDocumentId = $privateResponse['body']['$id'];

        $publicDocument = $this->client->call(
            Client::METHOD_PATCH,
            $this->getRecordUrl($databaseId, $publicCollectionId, $publicDocumentId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ],
            [
                'data' => [
                    'title' => 'Thor: Ragnarok',
                ],
            ]
        );

        $this->assertEquals(200, $publicDocument['headers']['status-code']);
        $this->assertEquals('Thor: Ragnarok', $publicDocument['body']['title']);

        $privateDocument = $this->client->call(
            Client::METHOD_PATCH,
            $this->getRecordUrl($databaseId, $privateCollectionId, $privateDocumentId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ],
            [
                'data' => [
                    'title' => 'Thor: Ragnarok',
                ],
            ]
        );

        $this->assertEquals(401, $privateDocument['headers']['status-code']);

        $publicDocument = $this->client->call(
            Client::METHOD_DELETE,
            $this->getRecordUrl($databaseId, $publicCollectionId, $publicDocumentId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]
        );

        $this->assertEquals(204, $publicDocument['headers']['status-code']);

        $privateDocument = $this->client->call(
            Client::METHOD_DELETE,
            $this->getRecordUrl($databaseId, $privateCollectionId, $privateDocumentId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]
        );

        $this->assertEquals(401, $privateDocument['headers']['status-code']);
    }

    public function testGuestWriteDocumentWithPermissions()
    {
        $database = $this->client->call(
            Client::METHOD_POST,
            $this->getDatabaseUrl(),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]),
            [
                'databaseId' => Id::unique(),
                'name' => 'GuestPermissionsWrite',
            ]
        );
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('GuestPermissionsWrite', $database['body']['name']);

        $databaseId = $database['body']['$id'];
        $movies = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($databaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Movies',
                'permissions' => [
                    Permission::create(Role::any()),
                ],
                $this->getSecurityParam() => true
            ]
        );

        $moviesId = $movies['body']['$id'];

        $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $moviesId, 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );

        $this->waitForAttribute($databaseId, $moviesId, 'title');

        $document = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $moviesId),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ],
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Thor: Ragnarok',
                ],
                'permissions' => [
                    Permission::read(Role::any()),
                ]
            ]
        );

        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertEquals('Thor: Ragnarok', $document['body']['title']);
    }

    public array $memberCollections = [];

    public function createMemberUsers(): array
    {
        return [
            'user1' => $this->createUser('user1', 'lorem@ipsum.com'),
            'user2' => $this->createUser('user2', 'dolor@ipsum.com'),
        ];
    }

    public static function memberPermissionsProvider(): \Iterator
    {
        yield [[Permission::read(Role::any())], 1, 1, 1];
        yield [[Permission::read(Role::users())], 1, 1, 1];
        yield [[Permission::read(Role::user(Id::custom('random')))], 1, 1, 0];
        yield [[Permission::read(Role::user(Id::custom('lorem'))), Permission::update(Role::user('lorem')), Permission::delete(Role::user('lorem'))], 1, 1, 0];
        yield [[Permission::read(Role::user(Id::custom('dolor'))), Permission::update(Role::user('dolor')), Permission::delete(Role::user('dolor'))], 1, 1, 0];
        yield [[Permission::read(Role::user(Id::custom('dolor'))), Permission::read(Role::user('lorem')), Permission::update(Role::user('dolor')), Permission::delete(Role::user('dolor'))], 1, 1, 0];
        yield [[Permission::update(Role::any()), Permission::delete(Role::any())], 1, 1, 0];
        yield [[Permission::read(Role::any()), Permission::update(Role::any()), Permission::delete(Role::any())], 1, 1, 1];
        yield [[Permission::read(Role::any()), Permission::update(Role::users()), Permission::delete(Role::users())], 1, 1, 1];
        yield [[Permission::read(Role::user(Id::custom('user1')))], 1, 1, 1];
        yield [[Permission::read(Role::user(Id::custom('user1'))), Permission::read(Role::user(Id::custom('user1')))], 1, 1, 1];
        yield [[Permission::read(Role::users()), Permission::update(Role::users()), Permission::delete(Role::users())], 1, 1, 1];
    }

    /**
     * Setup database helper with caching
     */
    protected function setupMemberDatabase(): array
    {
        $cacheKey = $this->getProject()['$id'] . '_' . static::class . '/member';

        if (!empty(self::$setupDatabaseCache[$cacheKey])) {
            return self::$setupDatabaseCache[$cacheKey];
        }

        $this->createMemberUsers();

        $db = $this->client->call(
            Client::METHOD_POST,
            $this->getDatabaseUrl(),
            $this->getServerHeader(),
            [
                'databaseId' => Id::unique(),
                'name' => 'Test Database',
            ]
        );
        $this->assertEquals(201, $db['headers']['status-code']);

        $databaseId = $db['body']['$id'];

        $public = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($databaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Movies',
                'permissions' => [
                    Permission::read(Role::any()),
                    Permission::create(Role::any()),
                    Permission::update(Role::any()),
                    Permission::delete(Role::any()),
                ],
                $this->getSecurityParam() => true,
            ]
        );
        $this->assertEquals(201, $public['headers']['status-code']);
        $this->memberCollections = ['public' => $public['body']['$id']];

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $this->memberCollections['public'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $response['headers']['status-code']);

        $private = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($databaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Private Movies',
                'permissions' => [
                    Permission::read(Role::users()),
                    Permission::create(Role::users()),
                    Permission::update(Role::users()),
                    Permission::delete(Role::users()),
                ],
                $this->getSecurityParam() => true,
            ]
        );
        $this->assertEquals(201, $private['headers']['status-code']);
        $this->memberCollections['private'] = $private['body']['$id'];

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $this->memberCollections['private'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $response['headers']['status-code']);

        $doconly = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($databaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Document Only Movies',
                'permissions' => [],
                $this->getSecurityParam() => true,
            ]
        );
        $this->assertEquals(201, $doconly['headers']['status-code']);
        $this->memberCollections['doconly'] = $doconly['body']['$id'];

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $this->memberCollections['doconly'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $response['headers']['status-code']);

        $this->waitForAttribute($databaseId, $this->memberCollections['public'], 'title');
        $this->waitForAttribute($databaseId, $this->memberCollections['private'], 'title');
        $this->waitForAttribute($databaseId, $this->memberCollections['doconly'], 'title');

        self::$setupDatabaseCache[$cacheKey] = [
            'users' => $this->users,
            'collections' => $this->memberCollections,
            'databaseId' => $databaseId
        ];

        return self::$setupDatabaseCache[$cacheKey];
    }

    /**
     * Setup database test
     */
    public function testSetupMemberDatabase(): void
    {
        $data = $this->setupMemberDatabase();
        $this->assertNotEmpty($data['databaseId']);
    }

    #[DataProvider('memberPermissionsProvider')]
    public function testMemberReadDocuments($permissions, $anyCount, $usersCount, $docOnlyCount)
    {
        $data = $this->setupMemberDatabase();
        $users = $data['users'];
        $collections = $data['collections'];
        $databaseId = $data['databaseId'];

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $collections['public']),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
                'permissions' => $permissions
            ]
        );
        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $collections['private']),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
                'permissions' => $permissions
            ]
        );
        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $collections['doconly']),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
                'permissions' => $permissions
            ]
        );
        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Check "any" permission collection
         */
        $documents = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $collections['public']),
            [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $users['user1']['session'],
            ]
        );

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThanOrEqual($anyCount, $documents['body']['total']);

        /**
         * Check "users" permission collection
         */
        $documents = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $collections['private']),
            [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $users['user1']['session'],
            ]
        );

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThanOrEqual($usersCount, $documents['body']['total']);

        /**
         * Check "user:user1" document only permission collection
         */
        $documents = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $collections['doconly']),
            [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $users['user1']['session'],
            ]
        );

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThanOrEqual($docOnlyCount, $documents['body']['total']);
    }

    public function testNestedRelatedDocumentsFollowTheirCollectionsPermissions(): void
    {
        $data = $this->setupMemberDatabase();
        $databaseId = $data['databaseId'];
        $user = $data['users']['user1'];
        $session = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $user['session'],
        ];

        $authors = $this->createNestedCollection($databaseId, 'Authors', [Permission::read(Role::users()), Permission::create(Role::users())], true);
        $readOnly = $this->createNestedCollection($databaseId, 'Read only books', [Permission::read(Role::users())], false);
        $ownedOnly = $this->createNestedCollection($databaseId, 'Owned books', [Permission::read(Role::users())], true);
        $writable = $this->createNestedCollection($databaseId, 'Writable books', [Permission::read(Role::users()), Permission::create(Role::users()), Permission::update(Role::users())], false);

        foreach ([$readOnly, $ownedOnly, $writable] as $key => $books) {
            $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $authors, 'relationship'), $this->getServerHeader(), [
                $this->getRelatedIdParam() => $books,
                'type' => RelationshipType::OneToMany->value,
                'key' => 'books' . $key,
                'twoWay' => true,
                'twoWayKey' => 'author',
                'onDelete' => RelationshipDeleteAction::SetNull->value,
            ]);
            $this->assertSame(202, $relationship['headers']['status-code']);
            $this->waitForAttribute($databaseId, $authors, 'books' . $key);
        }

        $stored = [];
        foreach (['readOnly' => [$readOnly, []], 'owned' => [$ownedOnly, [Permission::read(Role::user($user['$id'])), Permission::update(Role::user($user['$id']))]], 'unowned' => [$ownedOnly, []], 'writable' => [$writable, []]] as $name => [$books, $permissions]) {
            $book = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $books), $this->getServerHeader(), [
                $this->getRecordIdParam() => Id::unique(),
                'data' => ['title' => $name],
                'permissions' => $permissions,
            ]);
            $this->assertSame(201, $book['headers']['status-code']);
            $stored[$name] = $book['body']['$id'];
        }

        $create = fn (array $data, array $headers): array => $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $authors), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'Author', ...$data],
            'permissions' => [Permission::read(Role::users())],
        ]);

        $refused = $create(['books0' => [['title' => 'New']]], $session);
        $this->assertSame(401, $refused['headers']['status-code'], 'A new nested document needs create on its collection');
        $this->assertSame('user_unauthorized', $refused['body']['type']);
        $this->assertSame("No permissions provided for action 'create'", $refused['body']['message'], "Main reported the related collection's create check");

        $refused = $create(['books0' => [$stored['readOnly']]], $session);
        $this->assertSame(401, $refused['headers']['status-code'], 'Linking a stored document needs update on it');
        $this->assertSame('user_unauthorized', $refused['body']['type']);

        $refused = $create(['books1' => [$stored['unowned']]], $session);
        $this->assertSame(401, $refused['headers']['status-code'], 'Document security without an update permission refuses the link');
        $this->assertSame('user_unauthorized', $refused['body']['type']);

        $linked = $create(['books1' => [$stored['owned']], 'books2' => [$stored['writable'], ['title' => 'New']]], $session);
        $this->assertSame(201, $linked['headers']['status-code'], 'Document-level or collection-level update links; collection create creates');
        $this->assertSame([$stored['owned']], \array_column($linked['body']['books1'], '$id'));
        $this->assertCount(2, $linked['body']['books2']);

        $byKey = $create(['books0' => [$stored['readOnly'], ['title' => 'New']]], $this->getServerHeader());
        $this->assertSame(201, $byKey['headers']['status-code'], 'API keys are not limited by collection permissions');
        $this->assertCount(2, $byKey['body']['books0']);
    }

    public function testCursorTheCallerCannotReadIsNotFound(): void
    {
        $data = $this->setupMemberDatabase();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collections']['doconly'];
        $user = $data['users']['user1'];
        $session = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $user['session'],
        ];

        $ids = [];
        foreach (['readable' => [Permission::read(Role::user($user['$id']))], 'hidden' => []] as $name => $permissions) {
            $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $this->getServerHeader(), [
                $this->getRecordIdParam() => Id::unique(),
                'data' => ['title' => $name],
                'permissions' => $permissions,
            ]);
            $this->assertSame(201, $document['headers']['status-code']);
            $ids[$name] = $document['body']['$id'];
        }

        $list = fn (string $cursor, array $headers): array => $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            'queries' => [
                Query::orderAsc('title')->toString(),
                Query::cursorAfter(new Document(['$id' => $cursor]))->toString(),
            ],
        ]);

        $readable = $list($ids['readable'], $session);
        $this->assertSame(200, $readable['headers']['status-code'], 'A cursor the caller can read pages as before');

        $missingId = Id::unique();
        $missing = $list($missingId, $session);
        $this->assertSame(400, $missing['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $missing['body']['type']);

        $hidden = $list($ids['hidden'], $session);
        $this->assertSame(400, $hidden['headers']['status-code'], 'A cursor the caller cannot read answers like a missing one');
        $this->assertSame('general_cursor_not_found', $hidden['body']['type']);
        $this->assertSame(
            \str_replace($ids['hidden'], '', $hidden['body']['message']),
            \str_replace($missingId, '', $missing['body']['message']),
            'Only the cursor ID differs between an unreadable and a missing cursor',
        );

        $byKey = $list($ids['hidden'], $this->getServerHeader());
        $this->assertSame(200, $byKey['headers']['status-code'], 'API keys page past any document');
    }

    /**
     * @param list<string> $permissions
     */
    private function createNestedCollection(string $databaseId, string $name, array $permissions, bool $documentSecurity): string
    {
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $this->getServerHeader(), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => $name,
            'permissions' => $permissions,
            $this->getSecurityParam() => $documentSecurity,
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);

        $title = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collection['body']['$id'], 'string'), $this->getServerHeader(), [
            'key' => 'title',
            'size' => 256,
            'required' => false,
        ]);
        $this->assertSame(202, $title['headers']['status-code']);
        $this->waitForAttribute($databaseId, $collection['body']['$id'], 'title');

        return $collection['body']['$id'];
    }

    public array $teamCollections = [];

    public string $teamDatabaseId = 'testpermdb_legacy';

    public function createPermissionTeams(): array
    {
        return [
            'team1' => $this->createTeam('team1', 'Team 1'),
            'team2' => $this->createTeam('team2', 'Team 2'),
        ];
    }

    public function createTeamUsers(): array
    {
        return [
            'user1' => $this->createUser('user1', 'lorem@ipsum.com'),
            'user2' => $this->createUser('user2', 'dolor@ipsum.com'),
            'user3' => $this->createUser('user3', 'sit@ipsum.com'),
        ];
    }

    public function createTeamCollections($teams)
    {
        $db = $this->client->call(
            Client::METHOD_POST,
            $this->getDatabaseUrl(),
            $this->getServerHeader(),
            [
                'databaseId' => $this->teamDatabaseId,
                'name' => 'Test Database',
            ]
        );
        $this->assertEquals(201, $db['headers']['status-code']);

        $collection1 = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($this->teamDatabaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::custom('collection1'),
                'name' => 'Collection 1',
                'permissions' => [
                    Permission::read(Role::team($teams['team1']['$id'])),
                    Permission::create(Role::team($teams['team1']['$id'], 'admin')),
                    Permission::update(Role::team($teams['team1']['$id'], 'admin')),
                    Permission::delete(Role::team($teams['team1']['$id'], 'admin')),
                ],
            ]
        );

        $this->teamCollections['collection1'] = $collection1['body']['$id'];

        $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($this->teamDatabaseId, $this->teamCollections['collection1'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );

        $collection2 = $this->client->call(
            Client::METHOD_POST,
            $this->getContainerUrl($this->teamDatabaseId),
            $this->getServerHeader(),
            [
                $this->getContainerIdParam() => Id::custom('collection2'),
                'name' => 'Collection 2',
                'permissions' => [
                    Permission::read(Role::team($teams['team2']['$id'])),
                    Permission::create(Role::team($teams['team2']['$id'], 'owner')),
                    Permission::update(Role::team($teams['team2']['$id'], 'owner')),
                    Permission::delete(Role::team($teams['team2']['$id'], 'owner')),
                ]
            ]
        );

        $this->teamCollections['collection2'] = $collection2['body']['$id'];

        $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($this->teamDatabaseId, $this->teamCollections['collection2'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );

        $this->waitForAttribute($this->teamDatabaseId, $this->teamCollections['collection1'], 'title');
        $this->waitForAttribute($this->teamDatabaseId, $this->teamCollections['collection2'], 'title');

        return $this->teamCollections;
    }

    /*
     * $success = can $user read from $collection
     * [$user, $collection, $success]
     */
    public static function teamReadDocumentsProvider(): \Iterator
    {
        yield ['user1', 'collection1', true];
        yield ['user2', 'collection1', false];
        yield ['user3', 'collection1', true];
        yield ['user1', 'collection2', false];
        yield ['user2', 'collection2', true];
        yield ['user3', 'collection2', true];
    }

    /*
     * $success = can $user write to $collection
     * [$user, $collection, $success]
     */
    public static function teamWriteDocumentsProvider(): \Iterator
    {
        yield ['user1', 'collection1', true];
        yield ['user2', 'collection1', false];
        yield ['user3', 'collection1', false];
        yield ['user1', 'collection2', false];
        yield ['user2', 'collection2', true];
        yield ['user3', 'collection2', false];
    }

    /**
     * Setup database helper with caching
     */
    protected function setupTeamDatabase(): array
    {
        $cacheKey = $this->getProject()['$id'] . '_' . static::class . '/team';

        if (!empty(self::$setupDatabaseCache[$cacheKey])) {
            return self::$setupDatabaseCache[$cacheKey];
        }

        $this->createTeamUsers();
        $this->createPermissionTeams();

        $this->addToTeam('user1', 'team1', ['admin']);
        $this->addToTeam('user2', 'team2', ['owner']);

        // user3 in both teams but with no roles
        $this->addToTeam('user3', 'team1');
        $this->addToTeam('user3', 'team2');

        $this->createTeamCollections($this->teams);

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($this->teamDatabaseId, $this->teamCollections['collection1']),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Lorem',
                ],
            ]
        );
        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($this->teamDatabaseId, $this->teamCollections['collection2']),
            $this->getServerHeader(),
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Ipsum',
                ],
            ]
        );
        $this->assertEquals(201, $response['headers']['status-code']);

        self::$setupDatabaseCache[$cacheKey] = $this->users;

        return self::$setupDatabaseCache[$cacheKey];
    }

    /**
     * Setup database test
     */
    public function testSetupTeamDatabase(): void
    {
        $users = $this->setupTeamDatabase();
        $this->assertNotEmpty($users);
    }

    #[DataProvider('teamReadDocumentsProvider')]
    public function testTeamReadDocuments($user, $collection, $success)
    {
        $users = $this->setupTeamDatabase();

        $documents = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($this->teamDatabaseId, $collection),
            [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $users[$user]['session'],
            ]
        );

        if ($success) {
            $this->assertCount(1, $documents['body'][$this->getRecordResource()]);
        } else {
            $this->assertEquals(401, $documents['headers']['status-code']);
        }
    }

    #[DataProvider('teamWriteDocumentsProvider')]
    public function testTeamWriteDocuments($user, $collection, $success)
    {
        $users = $this->setupTeamDatabase();

        $documents = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($this->teamDatabaseId, $collection),
            [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $users[$user]['session'],
            ],
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Ipsum',
                ],
            ]
        );

        if ($success) {
            $this->assertEquals(201, $documents['headers']['status-code']);
        } else {
            // 401 if user is a part of team, 404 otherwise
            $this->assertContains($documents['headers']['status-code'], [401, 404]);
        }
    }

    public function testStagedUpsertGivesDefaultPermissionsToANewDocument(): void
    {
        $databaseId = $this->client->call(Client::METHOD_POST, $this->getDatabaseUrl(), $this->getServerHeader(), [
            'databaseId' => Id::unique(),
            'name' => 'Staged upserts',
        ])['body']['$id'];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $this->getServerHeader(), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Notes',
            'permissions' => [Permission::create(Role::users())],
            $this->getSecurityParam() => true,
            $this->getSchemaResource() => [['key' => 'title', 'type' => 'string', 'size' => 64, 'required' => true]],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $headers = ['content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id'], ...$this->getHeaders()];
        $own = Role::user($this->getUser()['$id']);
        $transactionId = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $headers)['body']['$id'];
        $staged = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $collectionId, 'new'), $headers, [
            'data' => ['title' => 'Staged'],
            'transactionId' => $transactionId,
        ]);
        $this->assertEquals(201, $staged['headers']['status-code']);
        $committed = $this->client->call(Client::METHOD_PATCH, $this->getTransactionUrl($transactionId), $headers, ['commit' => true]);
        $this->assertEquals(200, $committed['headers']['status-code']);

        $read = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, 'new'), $this->getServerHeader());
        $this->assertEquals('Staged', $read['body']['title']);
        $this->assertEquals([Permission::read($own), Permission::update($own), Permission::delete($own)], $read['body']['$permissions']);
    }

    public function testGuestCannotGenerateEmbeddings(): void
    {
        // No session, no key: a pure guest request.
        $response = $this->client->call(Client::METHOD_POST, '/embeddings/text', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'texts' => ['regression check'],
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }
}
