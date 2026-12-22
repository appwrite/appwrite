<?php

declare(strict_types=1);

namespace Tests\E2E\Services\TablesDB;

use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ApiTablesDB;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\SchemaPolling;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Services\Databases\DatabasesBase;
use Tests\E2E\Support\Databases\DatabasesPermissionsBase;
use Tests\E2E\Traits\DatabasesUrlHelpers;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Role;

final class TablesDBCustomClientTest extends Scope
{
    use DatabasesBase;
    use ProjectCustom;
    use SideClient;
    use ApiTablesDB;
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
        $this->assertEquals(201, $publicMovies['headers']['status-code']);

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
        $this->assertEquals(201, $privateMovies['headers']['status-code']);

        $publicCollection = ['id' => $publicMovies['body']['$id']];
        $privateCollection = ['id' => $privateMovies['body']['$id']];

        $publicSchema = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $publicCollection['id'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $publicSchema['headers']['status-code']);

        $privateSchema = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $privateCollection['id'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $privateSchema['headers']['status-code']);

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
        $this->assertEquals(201, $movies['headers']['status-code']);

        $moviesId = $movies['body']['$id'];

        $schema = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $moviesId, 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $schema['headers']['status-code']);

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

    public array $teamCollections = [];

    public string $teamDatabaseId = 'testpermdb_tablesdb';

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
        $this->assertEquals(201, $collection1['headers']['status-code']);

        $this->teamCollections['collection1'] = $collection1['body']['$id'];

        $schema1 = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($this->teamDatabaseId, $this->teamCollections['collection1'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $schema1['headers']['status-code']);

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
        $this->assertEquals(201, $collection2['headers']['status-code']);

        $this->teamCollections['collection2'] = $collection2['body']['$id'];

        $schema2 = $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($this->teamDatabaseId, $this->teamCollections['collection2'], 'string'),
            $this->getServerHeader(),
            [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]
        );
        $this->assertEquals(202, $schema2['headers']['status-code']);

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
}
