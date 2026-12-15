<?php

namespace Tests\E2E\Services\Databases;

use Appwrite\Extend\Exception;
use Tests\E2E\Client;
use Tests\E2E\Scopes\SchemaPolling;
use Tests\E2E\Services\Databases\Queries\AggregateShape;
use Tests\E2E\Services\Databases\Queries\DottedPaths;
use Tests\E2E\Services\Databases\Queries\JoinAliasDefault;
use Tests\E2E\Services\Databases\Queries\JoinCombos;
use Tests\E2E\Services\Databases\Queries\JoinOperators;
use Tests\E2E\Services\Databases\Queries\JoinPermissions;
use Tests\E2E\Services\Databases\Queries\JoinProjection;
use Tests\E2E\Services\Databases\Queries\JoinTypes;
use Tests\E2E\Services\Databases\Queries\RejectedMethods;
use Tests\E2E\Services\Databases\Queries\RejectedValues;
use Tests\E2E\Services\Databases\Queries\StatisticalAggregates;
use Tests\E2E\Services\Databases\Queries\Totals;
use Tests\E2E\Traits\DatabasesUrlHelpers;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Operator;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\RelationshipDeleteAction;
use Utopia\Database\RelationshipType;
use Utopia\Database\Role;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\Query\Schema\ColumnType;
use Utopia\Query\Schema\IndexType;

trait DatabasesBase
{
    use DatabasesUrlHelpers;
    use SchemaPolling;
    use AggregateShape;
    use JoinAliasDefault;
    use JoinTypes;
    use JoinOperators;
    use JoinPermissions;
    use JoinCombos;
    use JoinProjection;
    use StatisticalAggregates;
    use RejectedMethods;
    use RejectedValues;
    use Totals;
    use DottedPaths;
    use ErrorMessages;
    use RelationshipIndexes;

    /**
     * Static caches for test data - keyed by project ID to support parallel test runs
     */
    private static array $databaseCache = [];
    private static array $collectionCache = [];
    private static array $attributesCache = [];
    private static array $indexesCache = [];
    private static array $documentsCache = [];
    private static array $oneToOneCache = [];
    private static array $oneToManyCache = [];
    private static array $fulltextDocsCache = [];
    private static array $analyticsCache = [];

    /**
     * Get cache key for current test instance (based on project ID)
     */
    protected function getCacheKey(): string
    {
        return $this->getProject()['$id'] ?? 'default';
    }

    /**
     * Setup: Create database and return data
     * Uses static caching to avoid recreating resources
     */
    protected function setupDatabase(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$databaseCache[$cacheKey])) {
            return self::$databaseCache[$cacheKey];
        }

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Test Database'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);

        self::$databaseCache[$cacheKey] = ['databaseId' => $database['body']['$id']];
        return self::$databaseCache[$cacheKey];
    }

    /**
     * Helper to create an attribute on a collection.
     *
     * @param string $databaseId
     * @param string $collectionId
     * @param string $type
     * @param array<string, mixed> $payload
     *
     * @return array<string, mixed>
     */
    protected function createAttribute(string $databaseId, string $collectionId, string $type, array $payload): array
    {
        return $this->client->call(
            Client::METHOD_POST,
            $this->getSchemaUrl($databaseId, $collectionId) . '/' . $type,
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
            $payload
        );
    }


    /**
     * Setup: Create database and collections
     * Uses static caching to avoid recreating resources
     */
    protected function setupCollection(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$collectionCache[$cacheKey])) {
            return self::$collectionCache[$cacheKey];
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        $movies = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Movies',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $movies['headers']['status-code']);

        $actors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Actors',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $actors['headers']['status-code']);

        $books = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Books',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $books['headers']['status-code']);

        self::$collectionCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'moviesId' => $movies['body']['$id'],
            'actorsId' => $actors['body']['$id'],
            'booksId' => $books['body']['$id'],
        ];
        return self::$collectionCache[$cacheKey];
    }

    /**
     * Setup: Create database, collections, and attributes
     * Uses static caching to avoid recreating resources
     */
    protected function setupAttributes(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$attributesCache[$cacheKey])) {
            return self::$attributesCache[$cacheKey];
        }

        $data = $this->setupCollection();
        $databaseId = $data['databaseId'];

        if (!$this->getSupportForAttributes()) {
            self::$attributesCache[$cacheKey] = $data;
            return self::$attributesCache[$cacheKey];
        }
        $title = $this->createAttribute($databaseId, $data['moviesId'], 'string', [
            'key' => 'title',
            'size' => 256,
            'required' => true,
        ]);

        $description = $this->createAttribute($databaseId, $data['moviesId'], 'string', [
            'key' => 'description',
            'size' => 512,
            'required' => false,
            'default' => '',
        ]);

        $tagline = $this->createAttribute($databaseId, $data['moviesId'], 'string', [
            'key' => 'tagline',
            'size' => 512,
            'required' => false,
            'default' => '',
        ]);

        $releaseYear = $this->createAttribute($databaseId, $data['moviesId'], 'integer', [
            'key' => 'releaseYear',
            'required' => true,
            'min' => 1900,
            'max' => 2200,
        ]);

        $duration = $this->createAttribute($databaseId, $data['moviesId'], 'integer', [
            'key' => 'duration',
            'required' => false,
            'min' => 60,
        ]);

        $actors = $this->createAttribute($databaseId, $data['moviesId'], 'string', [
            'key' => 'actors',
            'size' => 256,
            'required' => false,
            'array' => true,
        ]);

        $datetime = $this->createAttribute($databaseId, $data['moviesId'], 'datetime', [
            'key' => 'birthDay',
            'required' => false,
        ]);

        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $data['moviesId']) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $data['actorsId'],
            'type' => 'oneToMany',
            'twoWay' => true,
            'key' => 'starringActors',
            'twoWayKey' => 'movie'
        ]);

        $integers = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $data['moviesId']) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'integers',
            'required' => false,
            'array' => true,
            'min' => 10,
            'max' => 99,
        ]);

        $this->assertEquals(202, $title['headers']['status-code']);
        $this->assertEquals(202, $description['headers']['status-code']);
        $this->assertEquals(202, $tagline['headers']['status-code']);
        $this->assertEquals(202, $releaseYear['headers']['status-code']);
        $this->assertEquals(202, $duration['headers']['status-code']);
        $this->assertEquals(202, $actors['headers']['status-code']);
        $this->assertEquals(202, $datetime['headers']['status-code']);
        $this->assertEquals(202, $relationship['headers']['status-code']);
        $this->assertEquals(202, $integers['headers']['status-code']);

        // Books collection attributes (for fulltext search tests)
        $bookTitle = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $data['booksId']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'title',
            'size' => 256,
            'required' => true,
        ]);

        $bookDescription = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $data['booksId']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'description',
            'size' => 2048,
            'required' => true,
        ]);

        $this->assertEquals(202, $bookTitle['headers']['status-code']);
        $this->assertEquals(202, $bookDescription['headers']['status-code']);

        // Cache before waiting so that if waitForAllAttributes times out,
        // subsequent calls don't try to re-create the same attributes (causing 409)
        self::$attributesCache[$cacheKey] = $data;

        // wait for database worker to create attributes
        $this->waitForAllAttributes($databaseId, $data['moviesId']);
        $this->waitForAllAttributes($databaseId, $data['booksId']);

        return self::$attributesCache[$cacheKey];
    }

    /**
     * Setup: Create database, collections, attributes, and indexes
     * Uses static caching to avoid recreating resources
     */
    protected function setupIndexes(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$indexesCache[$cacheKey])) {
            return self::$indexesCache[$cacheKey];
        }

        $data = $this->setupAttributes();
        $databaseId = $data['databaseId'];

        $titleIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'titleIndex',
            'type' => 'fulltext',
            $this->getIndexAttributesParam() => ['title'],
        ]);

        $releaseYearIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'releaseYear',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['releaseYear'],
        ]);

        $releaseWithDate1 = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'releaseYearDated',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['releaseYear', '$createdAt', '$updatedAt'],
        ]);

        $releaseWithDate2 = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'birthDay',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['birthDay'],
        ]);

        // Fulltext index on Books.description (for testNotSearch)
        $booksFtsIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $data['booksId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'fts_description',
            'type' => IndexType::Fulltext->value,
            $this->getIndexAttributesParam() => ['description'],
        ]);

        $this->assertEquals(202, $titleIndex['headers']['status-code']);
        $this->assertEquals(202, $releaseYearIndex['headers']['status-code']);
        $this->assertEquals(202, $releaseWithDate1['headers']['status-code']);
        $this->assertEquals(202, $releaseWithDate2['headers']['status-code']);
        $this->assertEquals(202, $booksFtsIndex['headers']['status-code']);

        // Cache before waiting so that if waitForAllIndexes times out,
        // subsequent calls don't try to re-create the same indexes (causing 409)
        self::$indexesCache[$cacheKey] = $data;

        $this->waitForAllIndexes($databaseId, $data['moviesId']);
        $this->waitForAllIndexes($databaseId, $data['booksId']);

        return self::$indexesCache[$cacheKey];
    }

    /**
     * Setup: Create database, collections, attributes, indexes, and documents
     * Uses static caching to avoid recreating resources
     */
    protected function setupDocuments(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$documentsCache[$cacheKey])) {
            return self::$documentsCache[$cacheKey];
        }

        $data = $this->setupIndexes();
        $databaseId = $data['databaseId'];

        $document1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Captain America',
                'releaseYear' => 1944,
                'birthDay' => '1975-06-12 14:12:55+02:00',
                'actors' => [
                    'Chris Evans',
                    'Samuel Jackson',
                ]
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $document2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Spider-Man: Far From Home',
                'releaseYear' => 2019,
                'birthDay' => null,
                'actors' => [
                    'Tom Holland',
                    'Zendaya Maree Stoermer',
                    'Samuel Jackson',
                ],
                'integers' => [50, 60]
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $document3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Spider-Man: Homecoming',
                'releaseYear' => 2017,
                'birthDay' => '1975-06-12 14:12:55 America/New_York',
                'duration' => 65,
                'actors' => [
                    'Tom Holland',
                    'Zendaya Maree Stoermer',
                ],
                'integers' => [50]
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $document1['headers']['status-code']);
        $this->assertEquals(201, $document2['headers']['status-code']);
        $this->assertEquals(201, $document3['headers']['status-code']);

        $data['documentIds'] = [
            $document1['body']['$id'],
            $document2['body']['$id'],
            $document3['body']['$id'],
        ];

        self::$documentsCache[$cacheKey] = $data;
        return self::$documentsCache[$cacheKey];
    }

    /**
     * Setup: Create one-to-one relationship collections
     * Uses static caching to avoid recreating resources
     */
    protected function setupOneToOneRelationship(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$oneToOneCache[$cacheKey])) {
            return self::$oneToOneCache[$cacheKey];
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        $person = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'person',
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $person['headers']['status-code']);

        $library = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'library',
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $library['headers']['status-code']);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $person['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'fullName',
            'size' => 255,
            'required' => false,
        ]);

        $this->waitForAttribute($databaseId, $person['body']['$id'], 'fullName');

        $libraryName = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $library['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'libraryName',
            'size' => 255,
            'required' => true,
        ]);

        $this->waitForAttribute($databaseId, $library['body']['$id'], 'libraryName');
        $this->assertEquals(202, $libraryName['headers']['status-code']);

        if ($this->getSupportForRelationships()) {
            $relation = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $person['body']['$id']) . '/relationship', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                $this->getRelatedIdParam() => $library['body']['$id'],
                'type' => RelationshipType::OneToOne->value,
                'twoWay' => false,
                'key' => 'library',
            ]);

            if ($relation['headers']['status-code'] !== 409) {
                $this->assertEquals(202, $relation['headers']['status-code'], 'One-to-one relationship creation failed: ' . \json_encode($relation['body'] ?? 'no body'));
            }

            $this->waitForAttribute($databaseId, $person['body']['$id'], 'library');

            $serverHeaders = [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ];

            $libraryDocument = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $library['body']['$id']), $serverHeaders, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'libraryName' => 'Central Library',
                ],
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);
            $this->assertEquals(201, $libraryDocument['headers']['status-code'], 'Library document creation failed: ' . \json_encode($libraryDocument['body'] ?? 'no body'));

            $personDocument = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $person['body']['$id']), $serverHeaders, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'fullName' => 'Ada Lovelace',
                    'library' => $libraryDocument['body']['$id'],
                ],
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);
            $this->assertEquals(201, $personDocument['headers']['status-code'], 'Person document creation failed: ' . \json_encode($personDocument['body'] ?? 'no body'));
        }

        self::$oneToOneCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'personCollection' => $person['body']['$id'],
            'libraryCollection' => $library['body']['$id'],
        ];
        return self::$oneToOneCache[$cacheKey];
    }

    /**
     * Setup: Create one-to-many relationship collections (extends one-to-one)
     * Uses static caching to avoid recreating resources
     */
    protected function setupOneToManyRelationship(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$oneToManyCache[$cacheKey])) {
            return self::$oneToManyCache[$cacheKey];
        }

        $data = $this->setupOneToOneRelationship();
        $databaseId = $data['databaseId'];
        $personCollection = $data['personCollection'];
        $libraryCollection = $data['libraryCollection'];

        // One person can own several libraries
        $relation = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $personCollection) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $libraryCollection,
            'type' => RelationshipType::OneToMany->value,
            'twoWay' => true,
            'key' => 'libraries',
            'twoWayKey' => 'person_one_to_many',
        ]);

        // Handle 409 if relationship already exists (possible race condition in parallel mode)
        if ($relation['headers']['status-code'] === 409) {
            // Relationship already exists, just wait for it to be available
        } else {
            $this->assertEquals(202, $relation['headers']['status-code'], 'Relationship creation failed: ' . \json_encode($relation['body'] ?? 'no body'));
        }

        // Wait for both the relationship attribute and its twoWayKey to be available
        $this->waitForAttribute($databaseId, $personCollection, 'libraries');
        $this->waitForAttribute($databaseId, $libraryCollection, 'person_one_to_many');

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Create a person with libraries
        $person = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $personCollection), $serverHeaders, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'fullName' => 'Stevie Wonder',
                'libraries' => [
                    [
                        '$id' => Id::unique(),
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                        'libraryName' => 'Library 10',
                    ],
                    [
                        '$id' => Id::unique(),
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                        'libraryName' => 'Library 11',
                    ]
                ],
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ]
        ]);

        $this->assertEquals(201, $person['headers']['status-code'], 'Person with libraries creation failed: ' . \json_encode($person['body'] ?? 'no body'));

        // Create two person documents with null fullName for isNull query testing
        $nullPerson1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $personCollection), $serverHeaders, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'fullName' => null,
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ]
        ]);
        $this->assertEquals(201, $nullPerson1['headers']['status-code'], 'Null person 1 creation failed: ' . \json_encode($nullPerson1['body'] ?? 'no body'));

        $nullPerson2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $personCollection), $serverHeaders, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'fullName' => null,
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ]
        ]);
        $this->assertEquals(201, $nullPerson2['headers']['status-code'], 'Null person 2 creation failed: ' . \json_encode($nullPerson2['body'] ?? 'no body'));

        // Update onDelete to cascade
        $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $personCollection, 'relationship', 'libraries'), $serverHeaders, [
            'onDelete' => RelationshipDeleteAction::Cascade->value,
        ]);

        self::$oneToManyCache[$cacheKey] = ['databaseId' => $databaseId, 'personCollection' => $personCollection, 'libraryCollection' => $libraryCollection];
        return self::$oneToManyCache[$cacheKey];
    }

    /**
     * Setup: Insert fulltext search test documents into the cached Books collection.
     * Uses static caching to avoid inserting duplicate documents when multiple
     * test classes share the same worker process in ParaTest --functional mode.
     */
    protected function setupFulltextSearchDocuments(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$fulltextDocsCache[$cacheKey])) {
            return self::$fulltextDocsCache[$cacheKey];
        }

        $data = $this->setupIndexes();
        $databaseId = $data['databaseId'];
        $booksId = $data['booksId'];

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $booksId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Science Fiction Adventures',
                'description' => 'A thrilling journey through space and time',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $booksId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Romance Novel',
                'description' => 'A love story set in modern times',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $booksId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Mystery Thriller',
                'description' => 'A detective solves complex crimes',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ]
        ]);
        $this->assertEquals(201, $row3['headers']['status-code']);

        self::$fulltextDocsCache[$cacheKey] = $data;
        return self::$fulltextDocsCache[$cacheKey];
    }

    /**
     * Setup: Isolated customers/orders/payments fixture for join and aggregate queries
     * Uses static caching to avoid recreating resources
     */
    protected function setupAnalyticsFixture(): array
    {
        $cacheKey = $this->getCacheKey();
        if (!empty(self::$analyticsCache[$cacheKey])) {
            return self::$analyticsCache[$cacheKey];
        }

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Analytics Database'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);

        $databaseId = $database['body']['$id'];

        $customers = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'customers',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $customers['headers']['status-code']);

        $orders = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'orders',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $orders['headers']['status-code']);

        $payments = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'payments',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $payments['headers']['status-code']);

        $customersId = $customers['body']['$id'];
        $ordersId = $orders['body']['$id'];
        $paymentsId = $payments['body']['$id'];

        $customerName = $this->createAttribute($databaseId, $customersId, 'string', [
            'key' => 'name',
            'size' => 64,
            'required' => true,
        ]);
        $this->assertEquals(202, $customerName['headers']['status-code']);
        $this->waitForAttribute($databaseId, $customersId, 'name');

        $customerFlags = $this->createAttribute($databaseId, $customersId, 'integer', [
            'key' => 'flags',
            'required' => false,
        ]);
        $this->assertEquals(202, $customerFlags['headers']['status-code']);
        $this->waitForAttribute($databaseId, $customersId, 'flags');

        $orderCustomerId = $this->createAttribute($databaseId, $ordersId, 'string', [
            'key' => 'customerId',
            'size' => 36,
            'required' => false,
        ]);
        $this->assertEquals(202, $orderCustomerId['headers']['status-code']);
        $this->waitForAttribute($databaseId, $ordersId, 'customerId');

        $orderAmount = $this->createAttribute($databaseId, $ordersId, 'integer', [
            'key' => 'amount',
            'required' => false,
        ]);
        $this->assertEquals(202, $orderAmount['headers']['status-code']);
        $this->waitForAttribute($databaseId, $ordersId, 'amount');

        $orderStatus = $this->createAttribute($databaseId, $ordersId, 'string', [
            'key' => 'status',
            'size' => 16,
            'required' => false,
        ]);
        $this->assertEquals(202, $orderStatus['headers']['status-code']);
        $this->waitForAttribute($databaseId, $ordersId, 'status');

        $paymentOrderId = $this->createAttribute($databaseId, $paymentsId, 'string', [
            'key' => 'orderId',
            'size' => 36,
            'required' => true,
        ]);
        $this->assertEquals(202, $paymentOrderId['headers']['status-code']);
        $this->waitForAttribute($databaseId, $paymentsId, 'orderId');

        $paymentAmount = $this->createAttribute($databaseId, $paymentsId, 'integer', [
            'key' => 'amount',
            'required' => false,
        ]);
        $this->assertEquals(202, $paymentAmount['headers']['status-code']);
        $this->waitForAttribute($databaseId, $paymentsId, 'amount');

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $alice = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->getRecordIdParam() => 'alice',
            'data' => [
                'name' => 'Alice',
                'flags' => 7,
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $alice['headers']['status-code']);

        $bob = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->getRecordIdParam() => 'bob',
            'data' => [
                'name' => 'Bob',
                'flags' => 3,
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bob['headers']['status-code']);

        $carol = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $customersId), $serverHeaders, [
            $this->getRecordIdParam() => 'carol',
            'data' => [
                'name' => 'Carol',
                'flags' => 5,
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $carol['headers']['status-code']);

        $order1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $ordersId), $serverHeaders, [
            $this->getRecordIdParam() => 'o1',
            'data' => [
                'customerId' => 'alice',
                'amount' => 100,
                'status' => 'paid',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $order1['headers']['status-code']);

        $order2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $ordersId), $serverHeaders, [
            $this->getRecordIdParam() => 'o2',
            'data' => [
                'customerId' => 'alice',
                'amount' => 50,
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $order2['headers']['status-code']);

        $order3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $ordersId), $serverHeaders, [
            $this->getRecordIdParam() => 'o3',
            'data' => [
                'customerId' => 'bob',
                'amount' => 200,
                'status' => 'paid',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $order3['headers']['status-code']);

        $order4 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $ordersId), $serverHeaders, [
            $this->getRecordIdParam() => 'o4',
            'data' => [
                'amount' => 25,
                'status' => 'paid',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $order4['headers']['status-code']);

        $payment1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $paymentsId), $serverHeaders, [
            $this->getRecordIdParam() => 'p1',
            'data' => [
                'orderId' => 'o1',
                'amount' => 100,
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $payment1['headers']['status-code']);

        $payment2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $paymentsId), $serverHeaders, [
            $this->getRecordIdParam() => 'p2',
            'data' => [
                'orderId' => 'o3',
                'amount' => 200,
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $payment2['headers']['status-code']);

        self::$analyticsCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'customersId' => $customersId,
            'ordersId' => $ordersId,
            'paymentsId' => $paymentsId,
        ];

        return self::$analyticsCache[$cacheKey];
    }

    /**
     * Helper: Get list of documents (for tests that need document data)
     */
    protected function getDocumentsList(): array
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::orderDesc('releaseYear')->toString(),
            ],
        ]);

        return [$this->getRecordResource() => $documents['body'][$this->getRecordResource()], 'databaseId' => $databaseId];
    }

    public function testCreateDatabase(): void
    {
        /**
         * Test for SUCCESS
         */
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Test Database'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('Test Database', $database['body']['name']);
        $this->assertEquals($this->getDatabaseType(), $database['body']['type']);
    }

    public function testDatabaseStatus(): void
    {
        if ($this->getSide() === 'client') {
            // Databases are created and read with a server API key.
            $this->expectNotToPerformAssertions();
            return;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        /**
         * Test for SUCCESS
         * A newly created database defaults to the "ready" status.
         */
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Status Database',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertArrayHasKey('status', $database['body']);
        $this->assertEquals('ready', $database['body']['status']);

        $databaseId = $database['body']['$id'];

        /**
         * The status is persisted and returned on read.
         */
        $response = $this->client->call(Client::METHOD_GET, $this->getApiBasePath() . '/' . $databaseId, $headers);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('status', $response['body']);
        $this->assertEquals('ready', $response['body']['status']);
    }

    public function testUpdateDatabaseDescription(): void
    {
        if ($this->getSide() === 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $keyword = Id::unique();

        /**
         * Test for SUCCESS
         */
        $database = $this->client->call(Client::METHOD_POST, $this->getDatabaseUrl(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Orders',
            'description' => 'Customer orders tagged ' . $keyword,
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertSame('Customer orders tagged ' . $keyword, $database['body']['description']);

        $databaseId = $database['body']['$id'];

        $database = $this->client->call(Client::METHOD_GET, $this->getDatabaseUrl($databaseId), $headers);

        $this->assertEquals(200, $database['headers']['status-code']);
        $this->assertSame('Customer orders tagged ' . $keyword, $database['body']['description']);

        $databases = $this->client->call(Client::METHOD_GET, $this->getDatabaseUrl(), $headers, [
            'search' => $keyword,
        ]);

        $this->assertEquals(200, $databases['headers']['status-code']);
        $this->assertCount(1, $databases['body']['databases']);
        $this->assertSame($databaseId, $databases['body']['databases'][0]['$id']);

        $database = $this->client->call(Client::METHOD_PUT, $this->getDatabaseUrl($databaseId), $headers, [
            'name' => 'Orders',
            'description' => 'Invoices and refunds',
            'enabled' => false,
        ]);

        $this->assertEquals(200, $database['headers']['status-code']);
        $this->assertSame('Invoices and refunds', $database['body']['description']);
        $this->assertFalse($database['body']['enabled']);

        $database = $this->client->call(Client::METHOD_PUT, $this->getDatabaseUrl($databaseId), $headers, [
            'name' => 'Orders',
        ]);

        $this->assertEquals(200, $database['headers']['status-code']);
        $this->assertSame('Invoices and refunds', $database['body']['description']);
        $this->assertFalse($database['body']['enabled']);

        $database = $this->client->call(Client::METHOD_PUT, $this->getDatabaseUrl($databaseId), $headers, [
            'name' => 'Orders',
            'description' => '',
        ]);

        $this->assertEquals(200, $database['headers']['status-code']);
        $this->assertSame('', $database['body']['description']);

        $plain = $this->client->call(Client::METHOD_POST, $this->getDatabaseUrl(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Plain',
        ]);

        $this->assertEquals(201, $plain['headers']['status-code']);
        $this->assertSame('', $plain['body']['description']);

        /**
         * Test for FAILURE
         */
        $database = $this->client->call(Client::METHOD_POST, $this->getDatabaseUrl(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Too long',
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $database['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $database['body']['type']);

        $database = $this->client->call(Client::METHOD_PUT, $this->getDatabaseUrl($databaseId), $headers, [
            'name' => 'Orders',
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $database['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $database['body']['type']);
    }

    public function testCreateCollection(): void
    {
        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        /**
         * Test for SUCCESS
         */
        $movies = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Movies',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $movies['headers']['status-code']);
        $this->assertEquals($movies['body']['name'], 'Movies');
        $this->assertArrayHasKey('bytesMax', $movies['body']);
        $this->assertArrayHasKey('bytesUsed', $movies['body']);
        $this->assertIsInt($movies['body']['bytesMax']);
        $this->assertIsInt($movies['body']['bytesUsed']);
        $this->assertGreaterThanOrEqual(0, $movies['body']['bytesMax']);
        $this->assertGreaterThanOrEqual(0, $movies['body']['bytesUsed']);

        $actors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Actors',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $actors['headers']['status-code']);
        $this->assertEquals($actors['body']['name'], 'Actors');
    }

    public function testUpdateCollectionDescription(): void
    {
        if ($this->getSide() === 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $keyword = Id::unique();

        /**
         * Test for SUCCESS
         */
        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Catalog',
            'description' => 'Movies tagged ' . $keyword,
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);
        $this->assertSame('Movies tagged ' . $keyword, $container['body']['description']);

        $containerId = $container['body']['$id'];

        $container = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $containerId), $headers);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertSame('Movies tagged ' . $keyword, $container['body']['description']);

        $containers = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId), $headers, [
            'search' => $keyword,
        ]);

        $this->assertEquals(200, $containers['headers']['status-code']);
        $this->assertCount(1, $containers['body'][$this->getContainerResource()]);
        $this->assertSame($containerId, $containers['body'][$this->getContainerResource()][0]['$id']);

        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Catalog',
            'description' => 'Series and movies',
        ]);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertSame('Series and movies', $container['body']['description']);

        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Catalog',
        ]);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertSame('Series and movies', $container['body']['description']);

        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Catalog',
            'description' => '',
        ]);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertSame('', $container['body']['description']);

        $plain = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Plain',
        ]);

        $this->assertEquals(201, $plain['headers']['status-code']);
        $this->assertSame('', $plain['body']['description']);

        /**
         * Test for FAILURE
         */
        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Too long',
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $container['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $container['body']['type']);

        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Catalog',
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $container['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $container['body']['type']);
    }

    public function testUpdateCollectionKeepsOmittedFlags(): void
    {
        if ($this->getSide() === 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Secured',
            $this->getSecurityParam() => true,
            'enabled' => false,
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);
        $this->assertTrue($container['body'][$this->getSecurityResponseKey()]);
        $this->assertFalse($container['body']['enabled']);

        $containerId = $container['body']['$id'];

        /**
         * Test for SUCCESS
         */
        // A rename alone must not turn security off or re-enable the container
        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Renamed',
        ]);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertSame('Renamed', $container['body']['name']);
        $this->assertTrue($container['body'][$this->getSecurityResponseKey()]);
        $this->assertFalse($container['body']['enabled']);

        $container = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $containerId), $headers);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertTrue($container['body'][$this->getSecurityResponseKey()]);
        $this->assertFalse($container['body']['enabled']);

        // Explicit nulls keep the stored values too
        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Renamed',
            $this->getSecurityParam() => null,
            'enabled' => null,
        ]);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertTrue($container['body'][$this->getSecurityResponseKey()]);
        $this->assertFalse($container['body']['enabled']);

        // Values that are passed still apply
        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Renamed',
            $this->getSecurityParam() => false,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $container['headers']['status-code']);
        $this->assertFalse($container['body'][$this->getSecurityResponseKey()]);
        $this->assertTrue($container['body']['enabled']);

        /**
         * Test for FAILURE
         */
        $container = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Renamed',
            'enabled' => 'sometimes',
        ]);

        $this->assertEquals(400, $container['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $container['body']['type']);
    }

    public function testConsoleProject(): void
    {
        if ($this->getSide() === 'server') {
            // Server side can't get past the invalid key check anyway
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupCollection();

        $response = $this->client->call(
            Client::METHOD_GET,
            $this->getApiBasePath() . '/console/' . $this->getContainerResource() . '/' . $data['moviesId'] . '/' . $this->getRecordResource(),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
            ], $this->getHeaders())
        );

        // Access should be denied - 401 (forbidden) or 400 (invalid request) are both acceptable
        $this->assertContains($response['headers']['status-code'], [400, 401], 'Console project access should be denied');
        if ($response['headers']['status-code'] === 401) {
            $this->assertEquals('general_access_forbidden', $response['body']['type']);
            $this->assertEquals('This endpoint is not available for the console project. The Appwrite Console is a reserved project ID and cannot be used with the Appwrite SDKs and APIs. Please check if your project ID is correct.', $response['body']['message']);
        }

        $response = $this->client->call(
            Client::METHOD_GET,
            $this->getApiBasePath() . '/console/' . $this->getContainerResource() . '/' . $data['moviesId'] . '/' . $this->getRecordResource(),
            array_merge([
                'content-type' => 'application/json',
                // 'x-appwrite-project' => '', empty header
            ], $this->getHeaders())
        );
        // Request without project should be denied
        $this->assertContains($response['headers']['status-code'], [400, 401], 'Request without project should be denied');
        if ($response['headers']['status-code'] === 401) {
            $this->assertEquals('No Appwrite project was specified. Please specify your project ID when initializing your Appwrite SDK.', $response['body']['message']);
        }
    }

    public function testDisableCollection(): void
    {
        $data = $this->setupCollection();
        $databaseId = $data['databaseId'];
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'name' => 'Movies',
            'enabled' => false,
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['enabled']);
        $this->assertArrayHasKey('bytesMax', $response['body']);
        $this->assertArrayHasKey('bytesUsed', $response['body']);

        if ($this->getSide() === 'client') {
            $responseCreateDocument = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Captain America',
                ],
                'permissions' => [
                    Permission::read(Role::user($this->getUser()['$id'])),
                    Permission::update(Role::user($this->getUser()['$id'])),
                    Permission::delete(Role::user($this->getUser()['$id'])),
                ],
            ]);

            $this->assertEquals(404, $responseCreateDocument['headers']['status-code']);

            $responseListDocument = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertEquals(404, $responseListDocument['headers']['status-code']);

            $responseGetDocument = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/someID', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertEquals(404, $responseGetDocument['headers']['status-code']);
        }

        $response = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'name' => 'Movies',
            'enabled' => true,
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['enabled']);
    }

    /**
     * Regression: increment/decrement must honor the collection `enabled` flag like every
     * other document action. Before the fix these two endpoints skipped the enabled gate,
     * so a client session kept mutating numeric attributes in a disabled collection.
     */
    public function testDisabledCollectionBlocksIncrement(): void
    {
        if ($this->getSide() !== 'client') {
            $this->markTestSkipped('The enabled gate only applies to non-privileged (client) callers');
        }

        $databaseId = $this->setupDatabase()['databaseId'];

        // A self-contained collection the acting client user can create and update in.
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Counters',
            'permissions' => [
                Permission::create(Role::users()),
                Permission::read(Role::users()),
            ],
            $this->getSecurityParam() => true,
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        if ($this->getSupportForAttributes()) {
            $attribute = $this->createAttribute($databaseId, $collectionId, 'integer', [
                'key' => 'count',
                'required' => false,
            ]);
            $this->assertEquals(202, $attribute['headers']['status-code']);
            $this->waitForAllAttributes($databaseId, $collectionId);
        }

        // Create a document while the collection is enabled, owned by the acting user.
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'count' => 1,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];

        // Increment works while the collection is enabled.
        $response = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/increment', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['value' => 1]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['count']);

        // Disable the collection (keep its permissions and document security intact).
        $disable = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'name' => 'Counters',
            'permissions' => [
                Permission::create(Role::users()),
                Permission::read(Role::users()),
            ],
            'enabled' => false,
            $this->getSecurityParam() => true,
        ]);
        $this->assertEquals(200, $disable['headers']['status-code']);
        $this->assertFalse($disable['body']['enabled']);

        // Test for FAILURE: increment and decrement must be refused on the disabled
        // collection, exactly like create/update/delete/get (404).
        $increment = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/increment', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['value' => 1]);
        $this->assertEquals(404, $increment['headers']['status-code']);

        $decrement = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['value' => 1]);
        $this->assertEquals(404, $decrement['headers']['status-code']);
    }

    /**
     * Regression: upsert must only role-check permissions the caller **supplied**, not
     * permissions **inherited** from the existing document (parity with update). Before the
     * fix, a non-privileged user with update permission upserting a shared document whose
     * stored permissions named roles they do not hold was refused (USER_UNAUTHORIZED), even
     * when they sent no permissions of their own.
     */
    public function testUpsertDoesNotRevalidateInheritedPermissions(): void
    {
        if ($this->getSide() !== 'client') {
            $this->markTestSkipped('The caller-role check only applies to non-privileged (client) callers');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $userId = $this->getUser()['$id'];
        $otherId = 'other' . \uniqid();

        // Collection with document-level security so the document's own permissions govern.
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Shared',
            'permissions' => [Permission::create(Role::users())],
            $this->getSecurityParam() => true,
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        if ($this->getSupportForAttributes()) {
            $attribute = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => 'title',
                'size' => 64,
                'required' => false,
            ]);
            $this->assertEquals(202, $attribute['headers']['status-code']);
            $this->waitForAllAttributes($databaseId, $collectionId);
        }

        // Create the document with the privileged key so it can carry roles the acting user
        // does not hold: the user may update it, but its read/delete name someone else.
        $documentId = Id::unique();
        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getRecordIdParam() => $documentId,
            'data' => ['title' => 'v1'],
            'permissions' => [
                Permission::read(Role::user($otherId)),
                Permission::update(Role::user($userId)),
                Permission::delete(Role::user($otherId)),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);

        // The acting user upserts (PUT) without supplying permissions. The inherited
        // read/delete(other) must NOT be re-checked against the caller's roles.
        $upsert = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => ['title' => 'v2'],
        ]);
        $this->assertEquals(200, $upsert['headers']['status-code']);
        $this->assertEquals('v2', $upsert['body']['title']);
    }

    public function testUpsertThroughCaseVariantIdCannotOverwriteDocument(): void
    {
        if ($this->getSide() !== 'client') {
            $this->markTestSkipped('The permission check only applies to non-privileged (client) callers');
        }
        if (!$this->getSupportForAttributes() || getenv('_APP_DB_ADAPTER') === 'mongodb') {
            $this->markTestSkipped('MongoDB keeps a case variant of an id a separate id, which its unique index rejects');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Any user may create; the stored document belongs to someone else
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $serverHeaders, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'CaseVariantUpsert',
            'permissions' => [Permission::create(Role::users())],
            $this->getSecurityParam() => true,
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $attribute = $this->createAttribute($databaseId, $collectionId, 'string', [
            'key' => 'title',
            'size' => 64,
            'required' => false,
        ]);
        $this->assertEquals(202, $attribute['headers']['status-code']);
        $this->waitForAllAttributes($databaseId, $collectionId);

        $ownerId = 'owner' . \uniqid();
        $documentId = 'case' . \bin2hex(\random_bytes(6));
        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $serverHeaders, [
            $this->getRecordIdParam() => $documentId,
            'data' => ['title' => 'original'],
            'permissions' => [
                Permission::read(Role::user($ownerId)),
                Permission::update(Role::user($ownerId)),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);

        // The database matches ids without regard to case: the upper-case id names the stored document, so the
        // upsert is an update the caller may not make, not a create that would overwrite it
        $upsert = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $collectionId, \strtoupper($documentId)), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => ['title' => 'overwritten'],
        ]);
        $this->assertEquals(401, $upsert['headers']['status-code']);

        $stored = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), $serverHeaders);
        $this->assertEquals(200, $stored['headers']['status-code']);
        $this->assertEquals($documentId, $stored['body']['$id']);
        $this->assertEquals('original', $stored['body']['title']);
        $this->assertContains(Permission::update(Role::user($ownerId)), $stored['body']['$permissions']);
    }

    public function testCreateAttributes(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        // Use dedicated collections for this test to avoid conflicts with setupAttributes()
        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        // Create dedicated collections for attribute testing (separate from shared collections)
        $movies = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'AttribTestMovies',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $movies['headers']['status-code']);
        $moviesId = $movies['body']['$id'];

        $actors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'AttribTestActors',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $actors['headers']['status-code']);
        $actorsId = $actors['body']['$id'];

        $title = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'title',
            'size' => 256,
            'required' => true,
        ]);

        $description = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'description',
            'size' => 500,
            'required' => false,
            'default' => '',
        ]);

        $tagline = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'tagline',
            'size' => 600,
            'required' => false,
            'default' => '',
        ]);

        $releaseYear = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'releaseYear',
            'required' => true,
            'min' => 1900,
            'max' => 2200,
        ]);

        $duration = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'duration',
            'required' => false,
            'min' => 60,
        ]);

        $actorsAttr = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'actors',
            'size' => 256,
            'required' => false,
            'array' => true,
        ]);

        $datetime = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/datetime', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'birthDay',
            'required' => false,
        ]);

        $relationship = null;
        if ($this->getSupportForRelationships()) {
            $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/relationship', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                $this->getRelatedIdParam() => $actorsId,
                'type' => 'oneToMany',
                'twoWay' => true,
                'key' => 'starringActors',
                'twoWayKey' => 'movie'
            ]);
        }

        $integers = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'integers',
            'required' => false,
            'array' => true,
            'min' => 10,
            'max' => 99,
        ]);

        $this->assertEquals(202, $title['headers']['status-code']);
        $this->assertEquals($title['body']['key'], 'title');
        $this->assertEquals($title['body']['type'], 'string');
        $this->assertEquals($title['body']['size'], 256);
        $this->assertEquals($title['body']['required'], true);
        $this->assertFalse($title['body']['encrypt']);
        $this->assertEquals(202, $description['headers']['status-code']);
        $this->assertEquals($description['body']['key'], 'description');
        $this->assertEquals($description['body']['type'], 'string');
        $this->assertEquals($description['body']['required'], false);
        $this->assertEquals($description['body']['default'], '');

        $this->assertEquals(202, $tagline['headers']['status-code']);
        $this->assertEquals($tagline['body']['key'], 'tagline');
        $this->assertEquals($tagline['body']['type'], 'string');
        $this->assertEquals($tagline['body']['required'], false);
        $this->assertEquals($tagline['body']['default'], '');

        $this->assertEquals(202, $releaseYear['headers']['status-code']);
        $this->assertEquals($releaseYear['body']['key'], 'releaseYear');
        $this->assertEquals($releaseYear['body']['type'], 'integer');
        $this->assertEquals($releaseYear['body']['required'], true);

        $this->assertEquals(202, $duration['headers']['status-code']);
        $this->assertEquals($duration['body']['key'], 'duration');
        $this->assertEquals($duration['body']['type'], 'integer');
        $this->assertEquals($duration['body']['required'], false);

        $this->assertEquals(202, $actorsAttr['headers']['status-code']);
        $this->assertEquals($actorsAttr['body']['key'], 'actors');
        $this->assertEquals($actorsAttr['body']['type'], 'string');
        $this->assertEquals($actorsAttr['body']['size'], 256);
        $this->assertEquals($actorsAttr['body']['required'], false);
        $this->assertEquals($actorsAttr['body']['array'], true);

        $this->assertEquals($datetime['headers']['status-code'], 202);
        $this->assertEquals($datetime['body']['key'], 'birthDay');
        $this->assertEquals($datetime['body']['type'], 'datetime');
        $this->assertEquals($datetime['body']['required'], false);

        // to meet mongodb duplicate attributes index limit
        $integers2 = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $moviesId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'integers2',
            'required' => false,
            'array' => true,
            'min' => 10,
            'max' => 99,
        ]);


        $this->assertEquals($description['body']['size'], 500);
        $this->assertEquals($tagline['body']['size'], 600);
        if ($this->getSupportForRelationships()) {
            $this->assertEquals($relationship['headers']['status-code'], 202);
            $this->assertEquals($relationship['body']['key'], 'starringActors');
            $this->assertEquals($relationship['body']['type'], 'relationship');
            $this->assertEquals($relationship['body'][$this->getRelatedResourceKey()], $actorsId);
            $this->assertEquals($relationship['body']['relationType'], 'oneToMany');
            $this->assertEquals($relationship['body']['twoWay'], true);
            $this->assertEquals($relationship['body']['twoWayKey'], 'movie');
        }

        $this->assertEquals(202, $integers['headers']['status-code']);
        $this->assertEquals($integers['body']['key'], 'integers');
        $this->assertEquals($integers['body']['type'], 'integer');
        $this->assertArrayNotHasKey('size', $integers['body']);
        $this->assertEquals($integers['body']['required'], false);
        $this->assertEquals($integers['body']['array'], true);

        $this->assertEquals(202, $integers2['headers']['status-code']);
        $this->assertEquals($integers2['body']['key'], 'integers2');
        $this->assertEquals($integers2['body']['type'], 'integer');
        $this->assertArrayNotHasKey('size', $integers2['body']);
        $this->assertEquals($integers2['body']['required'], false);
        $this->assertEquals($integers2['body']['array'], true);

        // wait for database worker to create attributes
        $this->waitForAllAttributes($databaseId, $moviesId);

        $movies = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $moviesId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $schemaResource = $this->getSchemaResource();
        $this->assertIsArray($movies['body'][$schemaResource]);
        $this->assertCount($this->getSupportForRelationships() ? 10 : 9, $movies['body'][$schemaResource]);
        $this->assertArrayHasKey('bytesMax', $movies['body']);
        $this->assertArrayHasKey('bytesUsed', $movies['body']);
        $this->assertGreaterThanOrEqual(0, $movies['body']['bytesUsed']);
        $this->assertEquals($movies['body'][$schemaResource][0]['key'], $title['body']['key']);
        $this->assertEquals($movies['body'][$schemaResource][1]['key'], $description['body']['key']);
        $this->assertEquals($movies['body'][$schemaResource][2]['key'], $tagline['body']['key']);
        $this->assertEquals($movies['body'][$schemaResource][3]['key'], $releaseYear['body']['key']);
        $this->assertEquals($movies['body'][$schemaResource][4]['key'], $duration['body']['key']);
        $this->assertEquals($movies['body'][$schemaResource][5]['key'], $actorsAttr['body']['key']);
        $this->assertEquals($movies['body'][$schemaResource][6]['key'], $datetime['body']['key']);
        if (!$this->getSupportForRelationships()) {
            $this->assertEquals($movies['body'][$schemaResource][7]['key'], $integers['body']['key']);
            $this->assertEquals($movies['body'][$schemaResource][8]['key'], $integers2['body']['key']);
        } else {
            $this->assertEquals($movies['body'][$schemaResource][7]['key'], $relationship['body']['key']);
            $this->assertEquals($movies['body'][$schemaResource][8]['key'], $integers['body']['key']);
            $this->assertEquals($movies['body'][$schemaResource][9]['key'], $integers2['body']['key']);
        }
    }

    /**
     * An inline numeric definition on create collection has to produce the same
     * document the dedicated endpoints write: the full width of the type when no
     * bounds are given, on a column wide enough to hold it.
     */
    public function testCreateCollectionInlineNumericRange(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $schemaResource = $this->getSchemaResource();

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Counters',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
            $schemaResource => [
                ['key' => 'counter', 'type' => ColumnType::Integer->value],
                ['key' => 'total', 'type' => ColumnType::BigInteger->value],
                ['key' => 'ratio', 'type' => ColumnType::Double->value],
                ['key' => 'bounded', 'type' => ColumnType::Integer->value, 'min' => 0, 'max' => 100],
                // The numeric endpoints take no size, so this one cannot narrow the
                // column below the int64 range the definition still declares
                ['key' => 'sized', 'type' => ColumnType::Integer->value, 'size' => 4],
            ],
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $schema = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $containerId), $headers);

        $this->assertEquals(200, $schema['headers']['status-code']);

        $byKey = [];
        foreach ($schema['body'][$schemaResource] as $attribute) {
            $byKey[$attribute['key']] = $attribute;
        }

        $this->assertSame(\PHP_INT_MIN, $byKey['sized']['min']);
        $this->assertSame(\PHP_INT_MAX, $byKey['sized']['max']);
        $this->assertSame(\PHP_INT_MIN, $byKey['counter']['min']);
        $this->assertSame(\PHP_INT_MAX, $byKey['counter']['max']);
        $this->assertSame(\PHP_INT_MIN, $byKey['total']['min']);
        $this->assertSame(\PHP_INT_MAX, $byKey['total']['max']);
        $this->assertSame(-\PHP_FLOAT_MAX, $byKey['ratio']['min']);
        $this->assertSame(\PHP_FLOAT_MAX, $byKey['ratio']['max']);

        // A bound that was asked for is kept as asked for
        $this->assertSame(0, $byKey['bounded']['min']);
        $this->assertSame(100, $byKey['bounded']['max']);

        // The bounds are only honest if the column is that wide. 5e9 overflows the
        // 4 byte column an implied INT32 range would have produced.
        $record = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'counter' => 5000000000,
                'total' => \PHP_INT_MAX,
                'sized' => 5000000000,
            ],
        ]);

        $this->assertEquals(201, $record['headers']['status-code']);
        $this->assertSame(5000000000, $record['body']['counter']);
        $this->assertSame(\PHP_INT_MAX, $record['body']['total']);
        $this->assertSame(5000000000, $record['body']['sized']);

        // A value outside a declared bound is still refused
        $rejected = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['bounded' => 101],
        ]);

        $this->assertEquals(400, $rejected['headers']['status-code']);

        // Same type, same collection, through the dedicated endpoint: the two paths
        // have to agree on what "no bounds" means
        $dedicated = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId, 'integer'), $headers, [
            'key' => 'dedicated',
            'required' => false,
        ]);

        $this->assertEquals(202, $dedicated['headers']['status-code']);
        $this->assertSame($byKey['counter']['min'], $dedicated['body']['min']);
        $this->assertSame($byKey['counter']['max'], $dedicated['body']['max']);
    }

    /**
     * A JSON number past PHP_INT_MAX decodes to a float. The dedicated endpoints
     * refuse it; an inline definition used to store it, leaving formatOptions
     * holding 9.223372036854776e+18 on a column typed as an integer.
     */
    public function testCreateCollectionInlineBoundBeyondInt64(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $schemaResource = $this->getSchemaResource();
        $containerId = Id::unique();

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => $containerId,
            'name' => 'Overflowing Bounds',
            $schemaResource => [
                // What a client that cannot hold an int64 sends back after reading
                // the default bounds off an existing column
                ['key' => 'counter', 'type' => ColumnType::Integer->value, 'min' => -9223372036854776000, 'max' => 9223372036854776000],
            ],
        ]);

        $this->assertEquals(400, $container['headers']['status-code']);
        $this->assertStringContainsString("Attribute 'counter'", (string) $container['body']['message']);

        // The rejected definition must not leave a collection behind
        $missing = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $containerId), $headers);
        $this->assertEquals(404, $missing['headers']['status-code']);

        // A bound sent as a string is not an integer either
        $stringBound = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'String Bounds',
            $schemaResource => [
                ['key' => 'counter', 'type' => ColumnType::Integer->value, 'max' => '9223372036854776000'],
            ],
        ]);

        $this->assertEquals(400, $stringBound['headers']['status-code']);
        $this->assertStringContainsString("Attribute 'counter'", (string) $stringBound['body']['message']);

        // The dedicated endpoint is the reference: it refuses the same bound
        $valid = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Dedicated Bounds',
        ]);

        $this->assertEquals(201, $valid['headers']['status-code']);

        $attribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $valid['body']['$id'], 'integer'), $headers, [
            'key' => 'counter',
            'required' => false,
            'max' => 9223372036854776000,
        ]);

        $this->assertEquals(400, $attribute['headers']['status-code']);

        $schema = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $valid['body']['$id']), $headers);

        $this->assertEquals(200, $schema['headers']['status-code']);
        $this->assertEquals(0, $schema['body']['total']);
    }

    /**
     * The dedicated float endpoint takes no size and stores a double with size 0,
     * so an inline double has to be stored the same way whatever size it was sent
     * with. The size is not part of the response model, only of the stored
     * attribute, so it is read back through a query on it.
     */
    public function testCreateCollectionInlineDoubleIgnoresSize(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $schemaResource = $this->getSchemaResource();

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Scores',
            $schemaResource => [
                ['key' => 'score', 'type' => ColumnType::Double->value, 'size' => 5],
            ],
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $dedicated = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId, 'float'), $headers, [
            'key' => 'ratio',
            'required' => false,
        ]);

        $this->assertEquals(202, $dedicated['headers']['status-code']);

        $unsized = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $containerId), $headers, [
            'queries' => [
                Query::equal('size', [0])->toString(),
            ],
        ]);

        $this->assertEquals(200, $unsized['headers']['status-code']);
        $this->assertSame(2, $unsized['body']['total']);

        $keys = \array_column($unsized['body'][$schemaResource], 'key');
        \sort($keys);

        $this->assertSame(['ratio', 'score'], $keys);
    }

    public function testCreateCollectionInlineInternalFiltersAreRefused(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $schemaResource = $this->getSchemaResource();
        $containerId = Id::unique();

        $internal = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => $containerId,
            'name' => 'Internal Filters',
            $schemaResource => [
                ['key' => 'name', 'type' => ColumnType::String->value, 'size' => 128, 'filters' => ['subQueryAttributes']],
            ],
        ]);

        $this->assertSame(400, $internal['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $internal['body']['type']);
        $this->assertSame("Invalid filter for attribute 'name': subQueryAttributes", $internal['body']['message']);

        $missing = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $containerId), $headers);
        $this->assertSame(404, $missing['headers']['status-code']);

        foreach ([
            'range on a datetime' => ['key' => 'published', 'type' => ColumnType::Datetime->value, 'filters' => ['range']],
            'a search filter beside encrypt' => ['key' => 'label', 'type' => ColumnType::String->value, 'size' => 256, 'filters' => ['encrypt', 'userSearch']],
            'a subquery filter on an integer' => ['key' => 'count', 'type' => ColumnType::Integer->value, 'filters' => ['subQueryKeys']],
        ] as $case => $attribute) {
            $rejected = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Rejected Filters',
                $schemaResource => [$attribute],
            ]);

            $this->assertSame(400, $rejected['headers']['status-code'], $case);
            $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $rejected['body']['type'], $case);
            $this->assertStringContainsString("attribute '" . $attribute['key'] . "'", $rejected['body']['message'], $case);
        }
    }

    /**
     * Columns that do not fit the row the adapter allows must name that limit.
     * It used to be reported as the database running out of tables, a limit that
     * does not exist, which discarded the only actionable detail.
     */
    public function testCreateCollectionInlineRowWidthExceeded(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        if (getenv('_APP_DB_ADAPTER') === 'mongodb') {
            $this->markTestSkipped('MongoDB has no row width limit to exceed');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $containerId = Id::unique();

        // Each of these spends 16002 bytes of the row, so five of them do not fit
        // the 65535-byte row every SQL adapter allows.
        $schema = [];
        for ($i = 0; $i < 5; $i++) {
            $schema[] = ['key' => 'wide' . $i, 'type' => ColumnType::String->value, 'size' => 4000];
        }

        $wide = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => $containerId,
            'name' => 'Wide',
            $this->getSchemaResource() => $schema,
        ]);

        $this->assertSame(400, $wide['headers']['status-code']);
        $this->assertSame(
            $this->isTablesAPI() ? Exception::COLUMN_LIMIT_EXCEEDED : Exception::ATTRIBUTE_LIMIT_EXCEEDED,
            $wide['body']['type'],
        );
        $this->assertStringContainsString('Document size limit of', $wide['body']['message']);
        $this->assertStringNotContainsString('maximum number of ' . $this->getContainerResource(), $wide['body']['message']);

        $missing = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $containerId), $headers);
        $this->assertSame(404, $missing['headers']['status-code']);
    }

    public function testCreateCollectionInlineEncryptedStringTooSmall(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $containerId = Id::unique();

        $rejected = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => $containerId,
            'name' => 'Inline Encrypted Too Small',
            $this->getSchemaResource() => [
                ['key' => 'secret', 'type' => ColumnType::String->value, 'size' => APP_DATABASE_ENCRYPT_SIZE_MIN - 1, 'filters' => ['encrypt']],
            ],
        ]);

        $this->assertSame(400, $rejected['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_BAD_REQUEST, $rejected['body']['type']);

        $missing = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $containerId), $headers);
        $this->assertSame(404, $missing['headers']['status-code']);

        $keyed = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Inline Encrypted Keyed',
            $this->getSchemaResource() => [
                ['key' => 'secret', 'type' => ColumnType::String->value, 'size' => APP_DATABASE_ENCRYPT_SIZE_MIN - 1, 'filters' => ['encrypt' => true]],
            ],
        ]);

        $this->assertSame(400, $keyed['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_BAD_REQUEST, $keyed['body']['type']);
    }

    /**
     * The filters the endpoints set still work inline: an encrypted string reads
     * back in plain text and cannot be queried, like one the string endpoint made.
     */
    public function testCreateCollectionInlineEncryptedString(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $schemaResource = $this->getSchemaResource();

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Inline Encrypted',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
            $schemaResource => [
                ['key' => 'secret', 'type' => ColumnType::String->value, 'size' => APP_DATABASE_ENCRYPT_SIZE_MIN, 'filters' => ['encrypt']],
                ['key' => 'published', 'type' => ColumnType::Datetime->value, 'filters' => ['datetime']],
            ],
        ]);

        $this->assertSame(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $secret = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $containerId, '', 'secret'), $headers);

        $this->assertSame(200, $secret['headers']['status-code']);
        $this->assertTrue($secret['body']['encrypt']);

        $record = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['secret' => 'hunter2'],
        ]);

        $this->assertSame(201, $record['headers']['status-code']);
        $this->assertSame('hunter2', $record['body']['secret']);

        $read = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId, $record['body']['$id']), $headers);

        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertSame('hunter2', $read['body']['secret']);

        $queried = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId), $headers, [
            'queries' => [
                Query::equal('secret', ['hunter2'])->toString(),
            ],
        ]);

        $this->assertSame(400, $queried['headers']['status-code']);
        $this->assertStringContainsString('Cannot query encrypted attribute', $queried['body']['message']);
    }

    /**
     * A bigint carries one stored type whichever path created it, so it is
     * updatable and listed by a type filter from either one.
     */
    public function testUpdateBigIntFromEveryCreationPath(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $schemaResource = $this->getSchemaResource();

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Totals',
            $schemaResource => [
                ['key' => 'inline', 'type' => ColumnType::BigInteger->value],
            ],
        ]);

        $this->assertSame(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $dedicated = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId, 'bigint'), $headers, [
            'key' => 'dedicated',
            'required' => false,
        ]);

        $this->assertSame(202, $dedicated['headers']['status-code']);

        $this->waitForAttribute($databaseId, $containerId, 'inline');
        $this->waitForAttribute($databaseId, $containerId, 'dedicated');

        foreach (['inline', 'dedicated'] as $key) {
            $updated = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId, 'bigint', $key), $headers, [
                'required' => false,
                'min' => 10,
                'max' => 5000,
                'default' => 20,
            ]);

            $this->assertSame(200, $updated['headers']['status-code'], "Updating the '{$key}' bigint failed: " . ($updated['body']['message'] ?? ''));
            $this->assertSame('bigint', $updated['body']['type']);
            $this->assertSame(10, $updated['body']['min']);
            $this->assertSame(5000, $updated['body']['max']);
            $this->assertSame(20, $updated['body']['default']);
        }

        $listed = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $containerId), $headers, [
            'queries' => [
                Query::equal('type', ['bigint'])->toString(),
            ],
        ]);

        $this->assertSame(200, $listed['headers']['status-code']);

        $keys = \array_column($listed['body'][$schemaResource], 'key');
        \sort($keys);

        $this->assertSame(['dedicated', 'inline'], $keys);
    }

    public function testCreateCollectionInlineDescription(): void
    {
        if ($this->getSide() === 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $schemaResource = $this->getSchemaResource();

        /**
         * Test for SUCCESS
         */
        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Charts',
            $schemaResource => [
                ['key' => 'rank', 'type' => ColumnType::Integer->value, 'description' => 'Position in the chart'],
            ],
            'indexes' => [
                ['key' => 'rankIndex', 'type' => IndexType::Key->value, 'attributes' => ['rank'], 'description' => 'Sorts the chart by rank'],
            ],
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);

        $containerId = $container['body']['$id'];

        $schema = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $containerId), $headers);

        $this->assertEquals(200, $schema['headers']['status-code']);
        $this->assertSame('Position in the chart', \array_column($schema['body'][$schemaResource], 'description', 'key')['rank']);

        $indexes = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $containerId), $headers);

        $this->assertEquals(200, $indexes['headers']['status-code']);
        $this->assertSame('Sorts the chart by rank', \array_column($indexes['body']['indexes'], 'description', 'key')['rankIndex']);

        /**
         * Test for FAILURE
         */
        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Too long column',
            $schemaResource => [
                ['key' => 'rank', 'type' => ColumnType::Integer->value, 'description' => \str_repeat('a', 1025)],
            ],
        ]);

        $this->assertEquals(400, $container['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $container['body']['type']);

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Too long index',
            $schemaResource => [
                ['key' => 'rank', 'type' => ColumnType::Integer->value],
            ],
            'indexes' => [
                ['key' => 'rankIndex', 'type' => IndexType::Key->value, 'attributes' => ['rank'], 'description' => \str_repeat('a', 1025)],
            ],
        ]);

        $this->assertEquals(400, $container['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $container['body']['type']);
    }

    public function testListAttributes(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $data = $this->setupAttributes();
        $databaseId = $data['databaseId'];
        $response = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'queries' => [
                Query::equal('type', ['string'])->toString(),
                Query::limit(2)->toString(),
                Query::cursorAfter(new Document(['$id' => 'title']))->toString()
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(2, \count($response['body'][$this->getSchemaResource()]));
        $response = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'queries' => [Query::select(['key'])->toString()],
        ]);
        $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);
        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testPatchAttribute(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'patch',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $this->assertEquals($collection['body']['name'], 'patch');

        $attribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collection['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'title',
            'required' => true,
            'size' => 100,
        ]);
        $this->assertEquals(202, $attribute['headers']['status-code']);
        $this->assertEquals($attribute['body']['size'], 100);

        $this->waitForAttribute($databaseId, $collection['body']['$id'], 'title');

        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collection['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'titleIndex',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['title'],
        ]);
        $this->assertEquals(202, $index['headers']['status-code']);

        $this->waitForIndex($databaseId, $collection['body']['$id'], 'titleIndex');

        /**
         * Update attribute size to exceed Index maximum length
         */
        $attribute = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collection['body']['$id']) . '/string/'.$attribute['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'required' => true,
            'default' => null,
            'size' => 2000, // updated to exceed index maximum length also for mongodb
        ]);

        $this->assertEquals(400, $attribute['headers']['status-code']);
        $this->assertStringContainsString('Index length is longer than the maximum:', $attribute['body']['message']);
    }

    public function testCreateIndexOnAttributeAsSoonAsAvailable(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Index on available attribute',
            $this->getSecurityParam() => true,
            'permissions' => [Permission::create(Role::user($this->getUser()['$id']))],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $keys = ['first', 'second', 'third', 'fourth', 'fifth'];
        foreach ($keys as $key) {
            $attribute = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => $key,
                'required' => false,
                'size' => 64,
            ]);
            $this->assertSame(202, $attribute['headers']['status-code']);

            $this->waitForAttribute($databaseId, $collectionId, $key, waitMs: 5);

            $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), $headers, [
                'key' => $key . 'Index',
                'type' => IndexType::Key->value,
                $this->getIndexAttributesParam() => [$key],
            ]);
            $this->assertSame(202, $index['headers']['status-code'], "Index on '{$key}' was rejected right after the attribute reported available: " . ($index['body']['message'] ?? ''));
        }

        foreach ($keys as $key) {
            $this->waitForIndex($databaseId, $collectionId, $key . 'Index');
        }
    }

    public function testUpdateEncryptedAttributeSize(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Encrypted sizes',
            $this->getSecurityParam() => true,
            'permissions' => [Permission::create(Role::user($this->getUser()['$id']))],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        foreach (['string', 'varchar'] as $type) {
            $encrypted = $this->createAttribute($databaseId, $collectionId, $type, [
                'key' => $type,
                'required' => false,
                'size' => 200,
                'encrypt' => true,
            ]);
            $this->assertEquals(202, $encrypted['headers']['status-code']);
            $this->waitForAttribute($databaseId, $collectionId, $type);

            $plain = $this->createAttribute($databaseId, $collectionId, $type, [
                'key' => $type . 'Plain',
                'required' => false,
                'size' => 200,
            ]);
            $this->assertEquals(202, $plain['headers']['status-code']);
            $this->waitForAttribute($databaseId, $collectionId, $type . 'Plain');

            /**
             * Test for FAILURE
             */
            $encrypted = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, $type, $type), $headers, [
                'required' => false,
                'default' => null,
                'size' => 149,
            ]);
            $this->assertEquals(400, $encrypted['headers']['status-code']);
            $this->assertStringContainsString('Encrypted strings require a minimum size', $encrypted['body']['message']);

            /**
             * Test for SUCCESS
             */
            $encrypted = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, $type, $type), $headers, [
                'required' => false,
                'default' => null,
                'size' => 150,
            ]);
            $this->assertEquals(200, $encrypted['headers']['status-code']);
            $this->assertEquals(150, $encrypted['body']['size']);

            $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [$type => 'a'],
            ]);
            $this->assertEquals(201, $document['headers']['status-code']);

            $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $document['body']['$id']), $headers);
            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertSame('a', $document['body'][$type]);

            $plain = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, $type, $type . 'Plain'), $headers, [
                'required' => false,
                'default' => null,
                'size' => 10,
            ]);
            $this->assertEquals(200, $plain['headers']['status-code']);
            $this->assertEquals(10, $plain['body']['size']);
        }
    }

    public function testUpdateIntegerAttributeWidensRange(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Widened integers',
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $attribute = $this->createAttribute($databaseId, $collectionId, 'integer', [
            'key' => 'count',
            'required' => false,
            'min' => -2147483648,
            'max' => 2147483647,
        ]);
        $this->assertEquals(202, $attribute['headers']['status-code']);
        $this->assertEquals(-2147483648, $attribute['body']['min']);
        $this->assertEquals(2147483647, $attribute['body']['max']);
        $this->waitForAttribute($databaseId, $collectionId, 'count');

        /**
         * Test for FAILURE
         */
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['count' => 2147483648],
        ]);
        $this->assertEquals(400, $document['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $attribute = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, 'integer', 'count'), $headers, [
            'required' => false,
            'default' => null,
            'min' => -3000000000,
            'max' => 3000000000,
        ]);
        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals(-3000000000, $attribute['body']['min']);
        $this->assertEquals(3000000000, $attribute['body']['max']);

        $documentIds = [];

        foreach ([2147483648, -2147483649] as $value) {
            $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => ['count' => $value],
            ]);
            $this->assertEquals(201, $document['headers']['status-code']);
            $this->assertEquals($value, $document['body']['count']);
            $documentIds[$value] = $document['body']['$id'];
        }

        foreach ($documentIds as $value => $documentId) {
            $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers);
            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertEquals($value, $document['body']['count']);
        }

        $attribute = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, 'integer', 'count'), $headers, [
            'required' => false,
            'default' => null,
            'min' => -2147483648,
            'max' => 2147483647,
        ]);
        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals(-2147483648, $attribute['body']['min']);
        $this->assertEquals(2147483647, $attribute['body']['max']);

        foreach ($documentIds as $value => $documentId) {
            $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers);
            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertEquals($value, $document['body']['count']);
        }

        /**
         * Test for FAILURE
         */
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['count' => 2147483648],
        ]);
        $this->assertEquals(400, $document['headers']['status-code']);
    }

    public function testUpdateAttributeClearsDefault(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Clear defaults',
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $defaults = [
            'string' => ['default' => 'original', 'size' => 100],
            'boolean' => ['default' => false],
        ];

        foreach ($defaults as $type => $options) {
            $attribute = $this->createAttribute($databaseId, $collectionId, $type, [
                'key' => $type,
                'required' => false,
                ...$options,
            ]);
            $this->assertEquals(202, $attribute['headers']['status-code']);
            $this->waitForAttribute($databaseId, $collectionId, $type);
        }

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['string' => null, 'boolean' => null],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertSame('original', $document['body']['string']);
        $this->assertFalse($document['body']['boolean']);

        // Clear the string default while renaming it, and the boolean one in place.
        foreach ($defaults as $type => $options) {
            $attribute = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, $type, $type), $headers, [
                ...$options,
                'required' => false,
                'default' => null,
                'newKey' => $type === 'string' ? 'renamed' : null,
            ]);
            $this->assertEquals(200, $attribute['headers']['status-code']);
        }

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['renamed' => null, 'boolean' => null],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertNull($document['body']['renamed']);
        $this->assertNull($document['body']['boolean']);
    }

    public function testUpdateRequiredAttributeAllowsPartialUpdate(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Required later',
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        foreach (['title' => true, 'note' => false] as $key => $required) {
            $attribute = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => $key,
                'required' => $required,
                'size' => 128,
            ]);
            $this->assertEquals(202, $attribute['headers']['status-code']);
            $this->waitForAttribute($databaseId, $collectionId, $key);
        }

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'original'],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];

        $second = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'original'],
        ]);
        $this->assertEquals(201, $second['headers']['status-code']);
        $secondId = $second['body']['$id'];

        $note = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, 'string', 'note'), $headers, [
            'required' => true,
            'default' => null,
            'size' => 128,
        ]);
        $this->assertEquals(200, $note['headers']['status-code']);
        $this->assertTrue($note['body']['required']);

        /**
         * Test for SUCCESS
         */
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers, [
            'data' => ['title' => 'renamed'],
        ]);
        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertSame('renamed', $updated['body']['title']);
        $this->assertNull($updated['body']['note']);

        $fetched = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers);
        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertSame('renamed', $fetched['body']['title']);
        $this->assertNull($fetched['body']['note']);

        $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $collectionId, $secondId), $headers, [
            'data' => ['title' => 'upserted'],
        ]);
        $this->assertEquals(200, $upserted['headers']['status-code']);
        $this->assertSame('upserted', $upserted['body']['title']);
        $this->assertNull($upserted['body']['note']);

        $filled = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers, [
            'data' => ['note' => 'present'],
        ]);
        $this->assertEquals(200, $filled['headers']['status-code']);
        $this->assertSame('present', $filled['body']['note']);

        /**
         * Test for FAILURE
         */
        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'missing note'],
        ]);
        $this->assertEquals(400, $created['headers']['status-code']);
        $this->assertStringContainsString('Missing required attribute "note"', $created['body']['message']);

        $cleared = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers, [
            'data' => ['note' => null],
        ]);
        $this->assertEquals(400, $cleared['headers']['status-code']);
        $this->assertStringContainsString('Missing required attribute "note"', $cleared['body']['message']);
    }

    public function testUpdateAttributeEnum(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Test Database 2'
        ]);

        $players = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($database['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Players',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        // Create enum attribute
        $attribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($database['body']['$id'], $players['body']['$id']) . '/enum', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'position',
            'elements' => ['goalkeeper', 'defender', 'midfielder', 'forward'],
            'required' => true,
            'array' => false,
        ]);

        $this->assertEquals(202, $attribute['headers']['status-code']);
        $this->assertEquals($attribute['body']['key'], 'position');
        $this->assertEquals($attribute['body']['elements'], ['goalkeeper', 'defender', 'midfielder', 'forward']);

        $this->waitForAttribute($database['body']['$id'], $players['body']['$id'], 'position');

        // Update enum attribute
        $attribute = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($database['body']['$id'], $players['body']['$id']) . '/enum/' . $attribute['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'elements' => ['goalkeeper', 'defender', 'midfielder', 'forward', 'coach'],
            'required' => true,
            'default' => null
        ]);

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals($attribute['body']['elements'], ['goalkeeper', 'defender', 'midfielder', 'forward', 'coach']);
    }

    public function testUpdateAttributeRejectsMismatchedType(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Mismatched Type Database'
        ]);

        $databaseId = $database['body']['$id'];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'MismatchedType',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $containerId = $container['body']['$id'];

        $created = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'label',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEquals(202, $created['headers']['status-code']);

        $this->waitForAttribute($databaseId, $containerId, 'label');

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId) . '/boolean/label', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'required' => false,
            'default' => false,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals($this->getSchemaParam() . '_type_invalid', $response['body']['type']);

        $email = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId) . '/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'contact',
            'required' => false,
        ]);

        $this->assertEquals(202, $email['headers']['status-code']);

        $this->waitForAttribute($databaseId, $containerId, 'contact');

        // Both are strings, so only the persisted format separates them.
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId) . '/string/contact', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'required' => false,
            'default' => 'plain',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals($this->getSchemaParam() . '_type_invalid', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId) . '/email/contact', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'required' => false,
            'default' => 'someone@example.com',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId) . '/string/label', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'required' => false,
            'default' => 'plain',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testUpdateRelationshipAttributeAliasPrecedence(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('Relationships are not supported by this database adapter');
        }

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Alias Precedence Database'
        ]);

        $databaseId = $database['body']['$id'];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'AliasPrecedence',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $containerId = $container['body']['$id'];

        $created = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'relationship',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEquals(202, $created['headers']['status-code']);

        $this->waitForAttribute($databaseId, $containerId, 'relationship');

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId, 'string', 'relationship'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'required' => false,
            'default' => 'plain',
        ]);

        // The typed route has a static segment where the legacy `/:key/relationship` alias
        // has a parameter, so it wins and the request reaches the string update keyed `relationship`.
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('relationship', $response['body']['key']);
        $this->assertEquals('plain', $response['body']['default']);
    }

    public function testCreateRelationshipAttributeDefaultTwoWayKeyConflict(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('Relationships are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $books = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Books',
        ]);

        $this->assertEquals(201, $books['headers']['status-code']);
        $booksId = $books['body']['$id'];

        $authors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Authors',
        ]);

        $this->assertEquals(201, $authors['headers']['status-code']);
        $authorsId = $authors['body']['$id'];

        $author = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $booksId, 'relationship'), $headers, [
            $this->getRelatedIdParam() => $authorsId,
            'type' => RelationshipType::OneToOne->value,
            'key' => 'author',
        ]);

        $this->assertEquals(202, $author['headers']['status-code']);
        $this->assertSame($booksId, $author['body']['twoWayKey']);

        $this->waitForAttribute($databaseId, $booksId, 'author');

        $editor = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $booksId, 'relationship'), $headers, [
            $this->getRelatedIdParam() => $authorsId,
            'type' => RelationshipType::OneToOne->value,
            'key' => 'editor',
        ]);

        $this->assertEquals(409, $editor['headers']['status-code']);
        $this->assertSame($this->getRecordResource() === 'rows' ? Exception::COLUMN_ALREADY_EXISTS : Exception::ATTRIBUTE_ALREADY_EXISTS, $editor['body']['type']);
        $this->assertStringContainsString("'{$booksId}'", $editor['body']['message']);
        $this->assertStringContainsString('twoWayKey', $editor['body']['message']);
    }

    /**
     * onDelete is optional when updating a relationship, and leaving it out keeps
     * the action the relationship already has, on both of its sides.
     */
    public function testUpdateRelationshipAttributeWithoutOnDelete(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('Relationships are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $books = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Books',
        ]);

        $this->assertEquals(201, $books['headers']['status-code']);
        $booksId = $books['body']['$id'];

        $authors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Authors',
        ]);

        $this->assertEquals(201, $authors['headers']['status-code']);
        $authorsId = $authors['body']['$id'];

        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $booksId, 'relationship'), $headers, [
            $this->getRelatedIdParam() => $authorsId,
            'type' => RelationshipType::OneToOne->value,
            'key' => 'author',
            'twoWay' => true,
            'twoWayKey' => 'book',
            'onDelete' => RelationshipDeleteAction::Cascade->value,
        ]);

        $this->assertEquals(202, $relationship['headers']['status-code']);

        $this->waitForAttribute($databaseId, $booksId, 'author');
        $this->waitForAttribute($databaseId, $authorsId, 'book');

        $renamed = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $booksId, 'relationship', 'author'), $headers, [
            'newKey' => 'writer',
        ]);

        $this->assertEquals(200, $renamed['headers']['status-code']);
        $this->assertSame('writer', $renamed['body']['key']);
        $this->assertSame(RelationshipDeleteAction::Cascade->value, $renamed['body']['onDelete']);

        $writer = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $booksId, '', 'writer'), $headers);

        $this->assertEquals(200, $writer['headers']['status-code']);
        $this->assertSame('book', $writer['body']['twoWayKey']);
        $this->assertSame(RelationshipDeleteAction::Cascade->value, $writer['body']['onDelete']);

        $book = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $authorsId, '', 'book'), $headers);

        $this->assertEquals(200, $book['headers']['status-code']);
        $this->assertSame('writer', $book['body']['twoWayKey']);
        $this->assertSame(RelationshipDeleteAction::Cascade->value, $book['body']['onDelete']);

        $legacyAliasUrl = $this->getSchemaUrl($databaseId, $booksId) . '/writer/relationship';
        $emptyUpdate = $this->client->call(Client::METHOD_PATCH, $legacyAliasUrl, $headers);

        $this->assertEquals(200, $emptyUpdate['headers']['status-code']);
        $this->assertSame('writer', $emptyUpdate['body']['key']);
        $this->assertSame(RelationshipDeleteAction::Cascade->value, $emptyUpdate['body']['onDelete']);
    }

    public function testUpdateRelationshipAttributeOnDeleteReachesBothSides(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('Relationships are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $books = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Books',
        ]);

        $this->assertSame(201, $books['headers']['status-code']);
        $booksId = $books['body']['$id'];

        $authors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Authors',
        ]);

        $this->assertSame(201, $authors['headers']['status-code']);
        $authorsId = $authors['body']['$id'];

        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $booksId, 'relationship'), $headers, [
            $this->getRelatedIdParam() => $authorsId,
            'type' => RelationshipType::OneToOne->value,
            'key' => 'author',
            'twoWay' => true,
            'twoWayKey' => 'book',
            'onDelete' => RelationshipDeleteAction::Cascade->value,
        ]);

        $this->assertSame(202, $relationship['headers']['status-code']);

        $this->waitForAttribute($databaseId, $booksId, 'author');
        $this->waitForAttribute($databaseId, $authorsId, 'book');

        /**
         * Test for SUCCESS
         */
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $booksId, 'relationship', 'author'), $headers, [
            'onDelete' => RelationshipDeleteAction::SetNull->value,
        ]);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame(RelationshipDeleteAction::SetNull->value, $updated['body']['onDelete']);

        $author = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $booksId, '', 'author'), $headers);

        $this->assertSame(200, $author['headers']['status-code']);
        $this->assertSame(RelationshipDeleteAction::SetNull->value, $author['body']['onDelete']);

        $book = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $authorsId, '', 'book'), $headers);

        $this->assertSame(200, $book['headers']['status-code']);
        $this->assertSame(RelationshipDeleteAction::SetNull->value, $book['body']['onDelete']);
    }

    public function testAttributeResponseModels(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $data = $this->setupAttributes();
        $databaseId = $data['databaseId'];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Response Models',
            // 'permissions' missing on purpose to make sure it's optional
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $this->assertEquals($collection['body']['name'], 'Response Models');

        $collectionId = $collection['body']['$id'];

        $attributesPath = $this->getSchemaUrl($databaseId, $collectionId);

        $string = $this->client->call(Client::METHOD_POST, $attributesPath . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'string',
            'size' => 16,
            'required' => false,
            'default' => 'default',
        ]);

        $email = $this->client->call(Client::METHOD_POST, $attributesPath . '/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'email',
            'required' => false,
            'default' => 'default@example.com',
        ]);

        $enum = $this->client->call(Client::METHOD_POST, $attributesPath . '/enum', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'enum',
            'elements' => ['yes', 'no', 'maybe'],
            'required' => false,
            'default' => 'maybe',
        ]);

        $ip = $this->client->call(Client::METHOD_POST, $attributesPath . '/ip', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'ip',
            'required' => false,
            'default' => '192.0.2.0',
        ]);

        $url = $this->client->call(Client::METHOD_POST, $attributesPath . '/url', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'url',
            'required' => false,
            'default' => 'http://example.com',
        ]);

        $integer = $this->client->call(Client::METHOD_POST, $attributesPath . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'integer',
            'required' => false,
            'min' => 1,
            'max' => 5,
            'default' => 3
        ]);

        $float = $this->client->call(Client::METHOD_POST, $attributesPath . '/float', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'float',
            'required' => false,
            'min' => 1.5,
            'max' => 5.5,
            'default' => 3.5
        ]);

        $boolean = $this->client->call(Client::METHOD_POST, $attributesPath . '/boolean', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'boolean',
            'required' => false,
            'default' => true,
        ]);

        $datetime = $this->client->call(Client::METHOD_POST, $attributesPath . '/datetime', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'datetime',
            'required' => false,
            'default' => null,
        ]);

        $relationship = null;
        if ($this->getSupportForRelationships()) {
            $relationship = $this->client->call(Client::METHOD_POST, $attributesPath . '/relationship', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                $this->getRelatedIdParam() => $data['actorsId'],
                'type' => 'oneToMany',
                'twoWay' => true,
                'key' => 'relationship',
                'twoWayKey' => 'twoWayKey'
            ]);
        }

        $strings = $this->client->call(Client::METHOD_POST, $attributesPath . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'names',
            'size' => 512,
            'required' => false,
            'array' => true,
        ]);

        $integers = $this->client->call(Client::METHOD_POST, $attributesPath . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'numbers',
            'required' => false,
            'array' => true,
            'min' => 1,
            'max' => 999,
        ]);

        $this->assertEquals(202, $string['headers']['status-code']);
        $this->assertEquals('string', $string['body']['key']);
        $this->assertEquals('string', $string['body']['type']);
        $this->assertEquals(false, $string['body']['required']);
        $this->assertEquals(false, $string['body']['array']);
        $this->assertEquals(16, $string['body']['size']);
        $this->assertEquals('default', $string['body']['default']);

        $this->assertEquals(202, $email['headers']['status-code']);
        $this->assertEquals('email', $email['body']['key']);
        $this->assertEquals('string', $email['body']['type']);
        $this->assertEquals(false, $email['body']['required']);
        $this->assertEquals(false, $email['body']['array']);
        $this->assertEquals('email', $email['body']['format']);
        $this->assertEquals('default@example.com', $email['body']['default']);

        $this->assertEquals(202, $enum['headers']['status-code']);
        $this->assertEquals('enum', $enum['body']['key']);
        $this->assertEquals('string', $enum['body']['type']);
        $this->assertEquals(false, $enum['body']['required']);
        $this->assertEquals(false, $enum['body']['array']);
        $this->assertEquals('enum', $enum['body']['format']);
        $this->assertEquals('maybe', $enum['body']['default']);
        $this->assertIsArray($enum['body']['elements']);
        $this->assertEquals(['yes', 'no', 'maybe'], $enum['body']['elements']);

        $this->assertEquals(202, $ip['headers']['status-code']);
        $this->assertEquals('ip', $ip['body']['key']);
        $this->assertEquals('string', $ip['body']['type']);
        $this->assertEquals(false, $ip['body']['required']);
        $this->assertEquals(false, $ip['body']['array']);
        $this->assertEquals('ip', $ip['body']['format']);
        $this->assertEquals('192.0.2.0', $ip['body']['default']);

        $this->assertEquals(202, $url['headers']['status-code']);
        $this->assertEquals('url', $url['body']['key']);
        $this->assertEquals('string', $url['body']['type']);
        $this->assertEquals(false, $url['body']['required']);
        $this->assertEquals(false, $url['body']['array']);
        $this->assertEquals('url', $url['body']['format']);
        $this->assertEquals('http://example.com', $url['body']['default']);

        $this->assertEquals(202, $integer['headers']['status-code']);
        $this->assertEquals('integer', $integer['body']['key']);
        $this->assertEquals('integer', $integer['body']['type']);
        $this->assertEquals(false, $integer['body']['required']);
        $this->assertEquals(false, $integer['body']['array']);
        $this->assertEquals(1, $integer['body']['min']);
        $this->assertEquals(5, $integer['body']['max']);
        $this->assertEquals(3, $integer['body']['default']);

        $this->assertEquals(202, $float['headers']['status-code']);
        $this->assertEquals('float', $float['body']['key']);
        $this->assertEquals('double', $float['body']['type']);
        $this->assertEquals(false, $float['body']['required']);
        $this->assertEquals(false, $float['body']['array']);
        $this->assertEquals(1.5, $float['body']['min']);
        $this->assertEquals(5.5, $float['body']['max']);
        $this->assertEquals(3.5, $float['body']['default']);

        $this->assertEquals(202, $boolean['headers']['status-code']);
        $this->assertEquals('boolean', $boolean['body']['key']);
        $this->assertEquals('boolean', $boolean['body']['type']);
        $this->assertEquals(false, $boolean['body']['required']);
        $this->assertEquals(false, $boolean['body']['array']);
        $this->assertEquals(true, $boolean['body']['default']);

        $this->assertEquals(202, $datetime['headers']['status-code']);
        $this->assertEquals('datetime', $datetime['body']['key']);
        $this->assertEquals('datetime', $datetime['body']['type']);
        $this->assertEquals(false, $datetime['body']['required']);
        $this->assertEquals(false, $datetime['body']['array']);
        $this->assertEquals(null, $datetime['body']['default']);

        if ($this->getSupportForRelationships()) {
            $this->assertEquals(202, $relationship['headers']['status-code']);
            $this->assertEquals('relationship', $relationship['body']['key']);
            $this->assertEquals('relationship', $relationship['body']['type']);
            $this->assertEquals(false, $relationship['body']['required']);
            $this->assertEquals(false, $relationship['body']['array']);
            $this->assertEquals($data['actorsId'], $relationship['body'][$this->getRelatedResourceKey()]);
            $this->assertEquals('oneToMany', $relationship['body']['relationType']);
            $this->assertEquals(true, $relationship['body']['twoWay']);
            $this->assertEquals('twoWayKey', $relationship['body']['twoWayKey']);
        }

        $this->assertEquals(202, $strings['headers']['status-code']);
        $this->assertEquals('names', $strings['body']['key']);
        $this->assertEquals('string', $strings['body']['type']);
        $this->assertEquals(false, $strings['body']['required']);
        $this->assertEquals(true, $strings['body']['array']);
        $this->assertEquals(null, $strings['body']['default']);

        $this->assertEquals(202, $integers['headers']['status-code']);
        $this->assertEquals('numbers', $integers['body']['key']);
        $this->assertEquals('integer', $integers['body']['type']);
        $this->assertEquals(false, $integers['body']['required']);
        $this->assertEquals(true, $integers['body']['array']);
        $this->assertEquals(1, $integers['body']['min']);
        $this->assertEquals(999, $integers['body']['max']);
        $this->assertEquals(null, $integers['body']['default']);

        // Wait for database worker to create attributes
        $this->waitForAllAttributes($databaseId, $collectionId);

        $stringResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $string['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $emailResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $email['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $enumResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $enum['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $ipResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $ip['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $urlResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $url['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $integerResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $integer['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $floatResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $float['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $booleanResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $boolean['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $datetimeResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $datetime['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $relationshipResponse = null;
        if ($this->getSupportForRelationships()) {
            $relationshipResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $relationship['body']['key'], array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]));
        }

        $stringsResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $strings['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $integersResponse = $this->client->call(Client::METHOD_GET, $attributesPath . '/' . $integers['body']['key'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $stringResponse['headers']['status-code']);
        $this->assertEquals($string['body']['key'], $stringResponse['body']['key']);
        $this->assertEquals($string['body']['type'], $stringResponse['body']['type']);
        $this->assertEquals('available', $stringResponse['body']['status']);
        $this->assertEquals($string['body']['required'], $stringResponse['body']['required']);
        $this->assertEquals($string['body']['array'], $stringResponse['body']['array']);
        $this->assertEquals(16, $stringResponse['body']['size']);
        $this->assertEquals($string['body']['default'], $stringResponse['body']['default']);

        $this->assertEquals(200, $emailResponse['headers']['status-code']);
        $this->assertEquals($email['body']['key'], $emailResponse['body']['key']);
        $this->assertEquals($email['body']['type'], $emailResponse['body']['type']);
        $this->assertEquals('available', $emailResponse['body']['status']);
        $this->assertEquals($email['body']['required'], $emailResponse['body']['required']);
        $this->assertEquals($email['body']['array'], $emailResponse['body']['array']);
        $this->assertEquals($email['body']['format'], $emailResponse['body']['format']);
        $this->assertEquals($email['body']['default'], $emailResponse['body']['default']);

        $this->assertEquals(200, $enumResponse['headers']['status-code']);
        $this->assertEquals($enum['body']['key'], $enumResponse['body']['key']);
        $this->assertEquals($enum['body']['type'], $enumResponse['body']['type']);
        $this->assertEquals('available', $enumResponse['body']['status']);
        $this->assertEquals($enum['body']['required'], $enumResponse['body']['required']);
        $this->assertEquals($enum['body']['array'], $enumResponse['body']['array']);
        $this->assertEquals($enum['body']['format'], $enumResponse['body']['format']);
        $this->assertEquals($enum['body']['default'], $enumResponse['body']['default']);
        $this->assertEquals($enum['body']['elements'], $enumResponse['body']['elements']);

        $this->assertEquals(200, $ipResponse['headers']['status-code']);
        $this->assertEquals($ip['body']['key'], $ipResponse['body']['key']);
        $this->assertEquals($ip['body']['type'], $ipResponse['body']['type']);
        $this->assertEquals('available', $ipResponse['body']['status']);
        $this->assertEquals($ip['body']['required'], $ipResponse['body']['required']);
        $this->assertEquals($ip['body']['array'], $ipResponse['body']['array']);
        $this->assertEquals($ip['body']['format'], $ipResponse['body']['format']);
        $this->assertEquals($ip['body']['default'], $ipResponse['body']['default']);

        $this->assertEquals(200, $urlResponse['headers']['status-code']);
        $this->assertEquals($url['body']['key'], $urlResponse['body']['key']);
        $this->assertEquals($url['body']['type'], $urlResponse['body']['type']);
        $this->assertEquals('available', $urlResponse['body']['status']);
        $this->assertEquals($url['body']['required'], $urlResponse['body']['required']);
        $this->assertEquals($url['body']['array'], $urlResponse['body']['array']);
        $this->assertEquals($url['body']['format'], $urlResponse['body']['format']);
        $this->assertEquals($url['body']['default'], $urlResponse['body']['default']);

        $this->assertEquals(200, $integerResponse['headers']['status-code']);
        $this->assertEquals($integer['body']['key'], $integerResponse['body']['key']);
        $this->assertEquals($integer['body']['type'], $integerResponse['body']['type']);
        $this->assertEquals('available', $integerResponse['body']['status']);
        $this->assertEquals($integer['body']['required'], $integerResponse['body']['required']);
        $this->assertEquals($integer['body']['array'], $integerResponse['body']['array']);
        $this->assertEquals($integer['body']['min'], $integerResponse['body']['min']);
        $this->assertEquals($integer['body']['max'], $integerResponse['body']['max']);
        $this->assertEquals($integer['body']['default'], $integerResponse['body']['default']);

        $this->assertEquals(200, $floatResponse['headers']['status-code']);
        $this->assertEquals($float['body']['key'], $floatResponse['body']['key']);
        $this->assertEquals($float['body']['type'], $floatResponse['body']['type']);
        $this->assertEquals('available', $floatResponse['body']['status']);
        $this->assertEquals($float['body']['required'], $floatResponse['body']['required']);
        $this->assertEquals($float['body']['array'], $floatResponse['body']['array']);
        $this->assertEquals($float['body']['min'], $floatResponse['body']['min']);
        $this->assertEquals($float['body']['max'], $floatResponse['body']['max']);
        $this->assertEquals($float['body']['default'], $floatResponse['body']['default']);

        $this->assertEquals(200, $booleanResponse['headers']['status-code']);
        $this->assertEquals($boolean['body']['key'], $booleanResponse['body']['key']);
        $this->assertEquals($boolean['body']['type'], $booleanResponse['body']['type']);
        $this->assertEquals('available', $booleanResponse['body']['status']);
        $this->assertEquals($boolean['body']['required'], $booleanResponse['body']['required']);
        $this->assertEquals($boolean['body']['array'], $booleanResponse['body']['array']);
        $this->assertEquals($boolean['body']['default'], $booleanResponse['body']['default']);

        $this->assertEquals(200, $datetimeResponse['headers']['status-code']);
        $this->assertEquals($datetime['body']['key'], $datetimeResponse['body']['key']);
        $this->assertEquals($datetime['body']['type'], $datetimeResponse['body']['type']);
        $this->assertEquals('available', $datetimeResponse['body']['status']);
        $this->assertEquals($datetime['body']['required'], $datetimeResponse['body']['required']);
        $this->assertEquals($datetime['body']['array'], $datetimeResponse['body']['array']);
        $this->assertEquals($datetime['body']['default'], $datetimeResponse['body']['default']);

        if ($this->getSupportForRelationships()) {
            $this->assertEquals(200, $relationshipResponse['headers']['status-code']);
            $this->assertEquals($relationship['body']['key'], $relationshipResponse['body']['key']);
            $this->assertEquals($relationship['body']['type'], $relationshipResponse['body']['type']);
            $this->assertEquals('available', $relationshipResponse['body']['status']);
            $this->assertEquals($relationship['body']['required'], $relationshipResponse['body']['required']);
            $this->assertEquals($relationship['body']['array'], $relationshipResponse['body']['array']);
            $this->assertEquals($relationship['body'][$this->getRelatedResourceKey()], $relationshipResponse['body'][$this->getRelatedResourceKey()]);
            $this->assertEquals($relationship['body']['relationType'], $relationshipResponse['body']['relationType']);
            $this->assertEquals($relationship['body']['twoWay'], $relationshipResponse['body']['twoWay']);
            $this->assertEquals($relationship['body']['twoWayKey'], $relationshipResponse['body']['twoWayKey']);
        }

        $attributes = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $attributes['headers']['status-code']);
        $this->assertEquals($this->getSupportForRelationships() ? 12 : 11, $attributes['body']['total']);

        /**
         * Test for SUCCESS with total=false
         */
        $attributesWithIncludeTotalFalse = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'total' => false
        ]);

        $this->assertEquals(200, $attributesWithIncludeTotalFalse['headers']['status-code']);
        $this->assertIsArray($attributesWithIncludeTotalFalse['body']);
        $this->assertIsArray($attributesWithIncludeTotalFalse['body'][$this->getSchemaResource()]);
        $this->assertIsInt($attributesWithIncludeTotalFalse['body']['total']);
        $this->assertEquals(0, $attributesWithIncludeTotalFalse['body']['total']);
        $this->assertGreaterThan(0, count($attributesWithIncludeTotalFalse['body'][$this->getSchemaResource()]));

        $attributes = $attributes['body'][$this->getSchemaResource()];
        $this->assertIsArray($attributes);

        $this->assertEquals($stringResponse['body']['key'], $attributes[0]['key']);
        $this->assertEquals($stringResponse['body']['type'], $attributes[0]['type']);
        $this->assertEquals($stringResponse['body']['status'], $attributes[0]['status']);
        $this->assertEquals($stringResponse['body']['required'], $attributes[0]['required']);
        $this->assertEquals($stringResponse['body']['array'], $attributes[0]['array']);
        $this->assertEquals($stringResponse['body']['size'], $attributes[0]['size']);
        $this->assertEquals($stringResponse['body']['default'], $attributes[0]['default']);

        $this->assertEquals($emailResponse['body']['key'], $attributes[1]['key']);
        $this->assertEquals($emailResponse['body']['type'], $attributes[1]['type']);
        $this->assertEquals($emailResponse['body']['status'], $attributes[1]['status']);
        $this->assertEquals($emailResponse['body']['required'], $attributes[1]['required']);
        $this->assertEquals($emailResponse['body']['array'], $attributes[1]['array']);
        $this->assertEquals($emailResponse['body']['default'], $attributes[1]['default']);
        $this->assertEquals($emailResponse['body']['format'], $attributes[1]['format']);

        $this->assertEquals($enumResponse['body']['key'], $attributes[2]['key']);
        $this->assertEquals($enumResponse['body']['type'], $attributes[2]['type']);
        $this->assertEquals($enumResponse['body']['status'], $attributes[2]['status']);
        $this->assertEquals($enumResponse['body']['required'], $attributes[2]['required']);
        $this->assertEquals($enumResponse['body']['array'], $attributes[2]['array']);
        $this->assertEquals($enumResponse['body']['default'], $attributes[2]['default']);
        $this->assertEquals($enumResponse['body']['format'], $attributes[2]['format']);
        $this->assertEquals($enumResponse['body']['elements'], $attributes[2]['elements']);

        $this->assertEquals($ipResponse['body']['key'], $attributes[3]['key']);
        $this->assertEquals($ipResponse['body']['type'], $attributes[3]['type']);
        $this->assertEquals($ipResponse['body']['status'], $attributes[3]['status']);
        $this->assertEquals($ipResponse['body']['required'], $attributes[3]['required']);
        $this->assertEquals($ipResponse['body']['array'], $attributes[3]['array']);
        $this->assertEquals($ipResponse['body']['default'], $attributes[3]['default']);
        $this->assertEquals($ipResponse['body']['format'], $attributes[3]['format']);

        $this->assertEquals($urlResponse['body']['key'], $attributes[4]['key']);
        $this->assertEquals($urlResponse['body']['type'], $attributes[4]['type']);
        $this->assertEquals($urlResponse['body']['status'], $attributes[4]['status']);
        $this->assertEquals($urlResponse['body']['required'], $attributes[4]['required']);
        $this->assertEquals($urlResponse['body']['array'], $attributes[4]['array']);
        $this->assertEquals($urlResponse['body']['default'], $attributes[4]['default']);
        $this->assertEquals($urlResponse['body']['format'], $attributes[4]['format']);

        $this->assertEquals($integerResponse['body']['key'], $attributes[5]['key']);
        $this->assertEquals($integerResponse['body']['type'], $attributes[5]['type']);
        $this->assertEquals($integerResponse['body']['status'], $attributes[5]['status']);
        $this->assertEquals($integerResponse['body']['required'], $attributes[5]['required']);
        $this->assertEquals($integerResponse['body']['array'], $attributes[5]['array']);
        $this->assertEquals($integerResponse['body']['default'], $attributes[5]['default']);
        $this->assertEquals($integerResponse['body']['min'], $attributes[5]['min']);
        $this->assertEquals($integerResponse['body']['max'], $attributes[5]['max']);

        $this->assertEquals($floatResponse['body']['key'], $attributes[6]['key']);
        $this->assertEquals($floatResponse['body']['type'], $attributes[6]['type']);
        $this->assertEquals($floatResponse['body']['status'], $attributes[6]['status']);
        $this->assertEquals($floatResponse['body']['required'], $attributes[6]['required']);
        $this->assertEquals($floatResponse['body']['array'], $attributes[6]['array']);
        $this->assertEquals($floatResponse['body']['default'], $attributes[6]['default']);
        $this->assertEquals($floatResponse['body']['min'], $attributes[6]['min']);
        $this->assertEquals($floatResponse['body']['max'], $attributes[6]['max']);

        $this->assertEquals($booleanResponse['body']['key'], $attributes[7]['key']);
        $this->assertEquals($booleanResponse['body']['type'], $attributes[7]['type']);
        $this->assertEquals($booleanResponse['body']['status'], $attributes[7]['status']);
        $this->assertEquals($booleanResponse['body']['required'], $attributes[7]['required']);
        $this->assertEquals($booleanResponse['body']['array'], $attributes[7]['array']);
        $this->assertEquals($booleanResponse['body']['default'], $attributes[7]['default']);

        $this->assertEquals($datetimeResponse['body']['key'], $attributes[8]['key']);
        $this->assertEquals($datetimeResponse['body']['type'], $attributes[8]['type']);
        $this->assertEquals($datetimeResponse['body']['status'], $attributes[8]['status']);
        $this->assertEquals($datetimeResponse['body']['required'], $attributes[8]['required']);
        $this->assertEquals($datetimeResponse['body']['array'], $attributes[8]['array']);
        $this->assertEquals($datetimeResponse['body']['default'], $attributes[8]['default']);

        $expectedCount = $this->getSupportForRelationships() ? 12 : 11;
        $this->assertCount($expectedCount, $attributes);
        // Relationship attribute assertions - only when relationships are supported
        $stringsIndex = 9;
        $integersIndex = 10;
        if ($this->getSupportForRelationships()) {
            $this->assertEquals($relationshipResponse['body']['key'], $attributes[9]['key']);
            $this->assertEquals($relationshipResponse['body']['type'], $attributes[9]['type']);
            $this->assertEquals($relationshipResponse['body']['status'], $attributes[9]['status']);
            $this->assertEquals($relationshipResponse['body']['required'], $attributes[9]['required']);
            $this->assertEquals($relationshipResponse['body']['array'], $attributes[9]['array']);
            $this->assertEquals($relationshipResponse['body'][$this->getRelatedResourceKey()], $attributes[9][$this->getRelatedResourceKey()]);
            $this->assertEquals($relationshipResponse['body']['relationType'], $attributes[9]['relationType']);
            $this->assertEquals($relationshipResponse['body']['twoWay'], $attributes[9]['twoWay']);
            $this->assertEquals($relationshipResponse['body']['twoWayKey'], $attributes[9]['twoWayKey']);
            $stringsIndex = 10;
            $integersIndex = 11;
        }

        $collection = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $collection['headers']['status-code']);

        $attributes = $collection['body'][$this->getSchemaResource()];

        $this->assertIsArray($attributes);

        $this->assertEquals($stringResponse['body']['key'], $attributes[0]['key']);
        $this->assertEquals($stringResponse['body']['type'], $attributes[0]['type']);
        $this->assertEquals($stringResponse['body']['status'], $attributes[0]['status']);
        $this->assertEquals($stringResponse['body']['required'], $attributes[0]['required']);
        $this->assertEquals($stringResponse['body']['array'], $attributes[0]['array']);
        $this->assertEquals($stringResponse['body']['size'], $attributes[0]['size']);
        $this->assertEquals($stringResponse['body']['default'], $attributes[0]['default']);

        $this->assertEquals($emailResponse['body']['key'], $attributes[1]['key']);
        $this->assertEquals($emailResponse['body']['type'], $attributes[1]['type']);
        $this->assertEquals($emailResponse['body']['status'], $attributes[1]['status']);
        $this->assertEquals($emailResponse['body']['required'], $attributes[1]['required']);
        $this->assertEquals($emailResponse['body']['array'], $attributes[1]['array']);
        $this->assertEquals($emailResponse['body']['default'], $attributes[1]['default']);
        $this->assertEquals($emailResponse['body']['format'], $attributes[1]['format']);

        $this->assertEquals($enumResponse['body']['key'], $attributes[2]['key']);
        $this->assertEquals($enumResponse['body']['type'], $attributes[2]['type']);
        $this->assertEquals($enumResponse['body']['status'], $attributes[2]['status']);
        $this->assertEquals($enumResponse['body']['required'], $attributes[2]['required']);
        $this->assertEquals($enumResponse['body']['array'], $attributes[2]['array']);
        $this->assertEquals($enumResponse['body']['default'], $attributes[2]['default']);
        $this->assertEquals($enumResponse['body']['format'], $attributes[2]['format']);
        $this->assertEquals($enumResponse['body']['elements'], $attributes[2]['elements']);

        $this->assertEquals($ipResponse['body']['key'], $attributes[3]['key']);
        $this->assertEquals($ipResponse['body']['type'], $attributes[3]['type']);
        $this->assertEquals($ipResponse['body']['status'], $attributes[3]['status']);
        $this->assertEquals($ipResponse['body']['required'], $attributes[3]['required']);
        $this->assertEquals($ipResponse['body']['array'], $attributes[3]['array']);
        $this->assertEquals($ipResponse['body']['default'], $attributes[3]['default']);
        $this->assertEquals($ipResponse['body']['format'], $attributes[3]['format']);

        $this->assertEquals($urlResponse['body']['key'], $attributes[4]['key']);
        $this->assertEquals($urlResponse['body']['type'], $attributes[4]['type']);
        $this->assertEquals($urlResponse['body']['status'], $attributes[4]['status']);
        $this->assertEquals($urlResponse['body']['required'], $attributes[4]['required']);
        $this->assertEquals($urlResponse['body']['array'], $attributes[4]['array']);
        $this->assertEquals($urlResponse['body']['default'], $attributes[4]['default']);
        $this->assertEquals($urlResponse['body']['format'], $attributes[4]['format']);

        $this->assertEquals($integerResponse['body']['key'], $attributes[5]['key']);
        $this->assertEquals($integerResponse['body']['type'], $attributes[5]['type']);
        $this->assertEquals($integerResponse['body']['status'], $attributes[5]['status']);
        $this->assertEquals($integerResponse['body']['required'], $attributes[5]['required']);
        $this->assertEquals($integerResponse['body']['array'], $attributes[5]['array']);
        $this->assertEquals($integerResponse['body']['default'], $attributes[5]['default']);
        $this->assertEquals($integerResponse['body']['min'], $attributes[5]['min']);
        $this->assertEquals($integerResponse['body']['max'], $attributes[5]['max']);

        $this->assertEquals($floatResponse['body']['key'], $attributes[6]['key']);
        $this->assertEquals($floatResponse['body']['type'], $attributes[6]['type']);
        $this->assertEquals($floatResponse['body']['status'], $attributes[6]['status']);
        $this->assertEquals($floatResponse['body']['required'], $attributes[6]['required']);
        $this->assertEquals($floatResponse['body']['array'], $attributes[6]['array']);
        $this->assertEquals($floatResponse['body']['default'], $attributes[6]['default']);
        $this->assertEquals($floatResponse['body']['min'], $attributes[6]['min']);
        $this->assertEquals($floatResponse['body']['max'], $attributes[6]['max']);

        $this->assertEquals($booleanResponse['body']['key'], $attributes[7]['key']);
        $this->assertEquals($booleanResponse['body']['type'], $attributes[7]['type']);
        $this->assertEquals($booleanResponse['body']['status'], $attributes[7]['status']);
        $this->assertEquals($booleanResponse['body']['required'], $attributes[7]['required']);
        $this->assertEquals($booleanResponse['body']['array'], $attributes[7]['array']);
        $this->assertEquals($booleanResponse['body']['default'], $attributes[7]['default']);

        $this->assertEquals($datetimeResponse['body']['key'], $attributes[8]['key']);
        $this->assertEquals($datetimeResponse['body']['type'], $attributes[8]['type']);
        $this->assertEquals($datetimeResponse['body']['status'], $attributes[8]['status']);
        $this->assertEquals($datetimeResponse['body']['required'], $attributes[8]['required']);
        $this->assertEquals($datetimeResponse['body']['array'], $attributes[8]['array']);
        $this->assertEquals($datetimeResponse['body']['default'], $attributes[8]['default']);


        $this->assertEquals($stringsResponse['body']['key'], $attributes[$stringsIndex]['key']);
        $this->assertEquals($stringsResponse['body']['type'], $attributes[$stringsIndex]['type']);
        $this->assertEquals($stringsResponse['body']['status'], $attributes[$stringsIndex]['status']);
        $this->assertEquals($stringsResponse['body']['required'], $attributes[$stringsIndex]['required']);
        $this->assertEquals($stringsResponse['body']['array'], $attributes[$stringsIndex]['array']);
        $this->assertEquals($stringsResponse['body']['default'], $attributes[$stringsIndex]['default']);

        $this->assertEquals($integersResponse['body']['key'], $attributes[$integersIndex]['key']);
        $this->assertEquals($integersResponse['body']['type'], $attributes[$integersIndex]['type']);
        $this->assertEquals($integersResponse['body']['status'], $attributes[$integersIndex]['status']);
        $this->assertEquals($integersResponse['body']['required'], $attributes[$integersIndex]['required']);
        $this->assertEquals($integersResponse['body']['array'], $attributes[$integersIndex]['array']);
        $this->assertEquals($integersResponse['body']['default'], $attributes[$integersIndex]['default']);
        $this->assertEquals($integersResponse['body']['min'], $attributes[$integersIndex]['min']);
        $this->assertEquals($integersResponse['body']['max'], $attributes[$integersIndex]['max']);
        $expectedCount = $this->getSupportForRelationships() ? 12 : 11;
        $this->assertCount($expectedCount, $attributes);
        // Relationship attribute assertions - only when relationships are supported
        $stringsIndex = 9;
        $integersIndex = 10;
        if ($this->getSupportForRelationships()) {
            $this->assertEquals($relationshipResponse['body']['key'], $attributes[9]['key']);
            $this->assertEquals($relationshipResponse['body']['type'], $attributes[9]['type']);
            $this->assertEquals($relationshipResponse['body']['status'], $attributes[9]['status']);
            $this->assertEquals($relationshipResponse['body']['required'], $attributes[9]['required']);
            $this->assertEquals($relationshipResponse['body']['array'], $attributes[9]['array']);
            $this->assertEquals($relationshipResponse['body'][$this->getRelatedResourceKey()], $attributes[9][$this->getRelatedResourceKey()]);
            $this->assertEquals($relationshipResponse['body']['relationType'], $attributes[9]['relationType']);
            $this->assertEquals($relationshipResponse['body']['twoWay'], $attributes[9]['twoWay']);
            $this->assertEquals($relationshipResponse['body']['twoWayKey'], $attributes[9]['twoWayKey']);
            $stringsIndex = 10;
            $integersIndex = 11;
        }

        /**
         * Test for FAILURE
         */
        $badEnum = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/enum', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'enum',
            'elements' => ['yes', 'no', ''],
            'required' => false,
            'default' => 'maybe',
        ]);

        $this->assertEquals(400, $badEnum['headers']['status-code']);
        $this->assertEquals('Invalid `elements` param: Value must a valid array no longer than 100 items and Value must be a valid string and at least 1 chars and no longer than 255 chars', $badEnum['body']['message']);
    }

    public function testUpdateAttributeDescription(): void
    {
        if ($this->getSide() === 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Described columns',
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);

        $containerId = $container['body']['$id'];

        $columns = [
            'string' => [['size' => 64], []],
            'varchar' => [['size' => 64], []],
            'text' => [[], []],
            'mediumtext' => [[], []],
            'longtext' => [[], []],
            'integer' => [[], []],
            'bigint' => [[], []],
            'float' => [[], []],
            'boolean' => [[], []],
            'datetime' => [[], []],
            'email' => [[], []],
            'ip' => [[], []],
            'url' => [[], []],
            'enum' => [['elements' => ['draft', 'published']], ['elements' => ['draft', 'published']]],
        ];

        if ($this->getSupportForSpatials()) {
            $columns['point'] = [[], []];
            $columns['line'] = [[], []];
            $columns['polygon'] = [[], []];
        }

        /**
         * Test for SUCCESS
         */
        foreach ($columns as $type => [$create]) {
            $column = $this->createAttribute($databaseId, $containerId, $type, \array_merge([
                'key' => $type,
                'required' => false,
                'description' => "Created {$type} column",
            ], $create));

            $this->assertEquals(202, $column['headers']['status-code'], $type);
            $this->assertSame("Created {$type} column", $column['body']['description'], $type);
        }

        if ($this->getSupportForRelationships()) {
            $related = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
                $this->getContainerIdParam() => Id::unique(),
                'name' => 'Described related',
            ]);

            $this->assertEquals(201, $related['headers']['status-code']);

            $column = $this->createAttribute($databaseId, $containerId, 'relationship', [
                $this->getRelatedIdParam() => $related['body']['$id'],
                'type' => RelationshipType::ManyToOne->value,
                'key' => 'relationship',
                'description' => 'Created relationship column',
            ]);

            $this->assertEquals(202, $column['headers']['status-code']);
            $this->assertSame('Created relationship column', $column['body']['description']);
        }

        $this->waitForAllAttributes($databaseId, $containerId);

        foreach ($columns as $type => [, $update]) {
            $column = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId, $type, $type), $headers, \array_merge([
                'required' => false,
                'default' => null,
                'description' => "Updated {$type} column",
            ], $update));

            $this->assertEquals(200, $column['headers']['status-code'], $type);
            $this->assertSame("Updated {$type} column", $column['body']['description'], $type);
        }

        if ($this->getSupportForRelationships()) {
            $column = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId, 'relationship', 'relationship'), $headers, [
                'onDelete' => RelationshipDeleteAction::Cascade->value,
                'description' => 'Updated relationship column',
            ]);

            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertSame('Updated relationship column', $column['body']['description']);

            $columns['relationship'] = [[], []];
        }

        $column = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId, 'integer', 'integer'), $headers, [
            'required' => false,
            'default' => null,
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertSame('Updated integer column', $column['body']['description']);

        $schema = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $containerId), $headers);

        $this->assertEquals(200, $schema['headers']['status-code']);

        $descriptions = \array_column($schema['body'][$this->getSchemaResource()], 'description', 'key');

        foreach (\array_keys($columns) as $type) {
            $this->assertSame("Updated {$type} column", $descriptions[$type] ?? null, $type);
        }

        /**
         * Test for FAILURE
         */
        $column = $this->createAttribute($databaseId, $containerId, 'boolean', [
            'key' => 'tooLong',
            'required' => false,
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $column['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $column['body']['type']);

        $column = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $containerId, 'boolean', 'boolean'), $headers, [
            'required' => false,
            'default' => null,
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $column['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $column['body']['type']);
    }

    public function testCreateIndexes(): void
    {
        // Use dedicated collection for index testing to avoid conflicts with setupIndexes()
        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        // Create dedicated collection for index testing
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'IndexTestCollection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        // Create attributes needed for index testing (only when supported).
        // DocumentsDB can still create indexes without a predefined schema.
        if ($this->getSupportForAttributes()) {
            $title = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $title['headers']['status-code']);

            $description = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => 'description',
                'size' => 512,
                'required' => false,
                'default' => '',
            ]);
            $this->assertEquals(202, $description['headers']['status-code']);

            $tagline = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => 'tagline',
                'size' => 512,
                'required' => false,
                'default' => '',
            ]);
            $this->assertEquals(202, $tagline['headers']['status-code']);

            $releaseYear = $this->createAttribute($databaseId, $collectionId, 'integer', [
                'key' => 'releaseYear',
                'required' => true,
                'min' => 1900,
                'max' => 2200,
            ]);
            $this->assertEquals(202, $releaseYear['headers']['status-code']);

            $actors = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => 'actors',
                'size' => 256,
                'required' => false,
                'array' => true,
            ]);
            $this->assertEquals(202, $actors['headers']['status-code']);

            $birthDay = $this->createAttribute($databaseId, $collectionId, 'datetime', [
                'key' => 'birthDay',
                'required' => false,
            ]);
            $this->assertEquals(202, $birthDay['headers']['status-code']);

            $integers = $this->createAttribute($databaseId, $collectionId, 'integer', [
                'key' => 'integers',
                'required' => false,
                'array' => true,
                'min' => 10,
                'max' => 99,
            ]);
            $this->assertEquals(202, $integers['headers']['status-code']);

            $integers2 = $this->createAttribute($databaseId, $collectionId, 'integer', [
                'key' => 'integers2',
                'required' => false,
                'array' => true,
                'min' => 10,
                'max' => 99,
            ]);
            $this->assertEquals(202, $integers2['headers']['status-code']);

            // Wait for attributes to be ready
            $this->waitForAllAttributes($databaseId, $collectionId);
        }

        $titleIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'titleIndex',
            'type' => 'fulltext',
            $this->getIndexAttributesParam() => ['title'],
        ]);

        $this->assertEquals(202, $titleIndex['headers']['status-code']);
        $this->assertEquals('titleIndex', $titleIndex['body']['key']);
        $this->assertEquals('fulltext', $titleIndex['body']['type']);
        $this->assertCount(1, $titleIndex['body'][$this->getSchemaResource()]);
        $this->assertEquals('title', $titleIndex['body'][$this->getSchemaResource()][0]);

        $releaseYearIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'releaseYear',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['releaseYear'],
        ]);

        $this->assertEquals(202, $releaseYearIndex['headers']['status-code']);
        $this->assertEquals('releaseYear', $releaseYearIndex['body']['key']);
        $this->assertEquals('key', $releaseYearIndex['body']['type']);
        $this->assertCount(1, $releaseYearIndex['body'][$this->getSchemaResource()]);
        $this->assertEquals('releaseYear', $releaseYearIndex['body'][$this->getSchemaResource()][0]);

        $releaseWithDate1 = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'releaseYearDated',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['releaseYear', '$createdAt', '$updatedAt'],
        ]);

        $this->assertEquals(202, $releaseWithDate1['headers']['status-code']);
        $this->assertEquals('releaseYearDated', $releaseWithDate1['body']['key']);
        $this->assertEquals('key', $releaseWithDate1['body']['type']);
        $this->assertCount(3, $releaseWithDate1['body'][$this->getSchemaResource()]);
        $this->assertEquals('releaseYear', $releaseWithDate1['body'][$this->getSchemaResource()][0]);
        $this->assertEquals('$createdAt', $releaseWithDate1['body'][$this->getSchemaResource()][1]);
        $this->assertEquals('$updatedAt', $releaseWithDate1['body'][$this->getSchemaResource()][2]);

        $releaseWithDate2 = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'birthDay',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['birthDay'],
        ]);

        $this->assertEquals(202, $releaseWithDate2['headers']['status-code']);
        $this->assertEquals('birthDay', $releaseWithDate2['body']['key']);
        $this->assertEquals('key', $releaseWithDate2['body']['type']);
        $this->assertCount(1, $releaseWithDate2['body'][$this->getSchemaResource()]);
        $this->assertEquals('birthDay', $releaseWithDate2['body'][$this->getSchemaResource()][0]);

        // Test for failure
        $fulltextReleaseYear = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'releaseYearDated',
            'type' => 'fulltext',
            $this->getIndexAttributesParam() => ['releaseYear'],
        ]);

        $this->assertEquals(400, $fulltextReleaseYear['headers']['status-code']);

        $noAttributes = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'none',
            'type' => 'key',
            $this->getIndexAttributesParam() => [],
        ]);

        $this->assertEquals(400, $noAttributes['headers']['status-code']);
        $this->assertEquals($noAttributes['body']['message'], 'No attributes provided for index');

        $duplicates = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'duplicate',
            'type' => 'fulltext',
            $this->getIndexAttributesParam() => ['releaseYear', 'releaseYear'],
        ]);

        $this->assertEquals(400, $duplicates['headers']['status-code']);
        $this->assertEquals($duplicates['body']['message'], 'Duplicate attributes provided');

        $tooLong = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'tooLong',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['description', 'tagline'],
        ]);

        // documentsdb isn't aware of the size so it will create
        if ($this->getSupportForAttributes()) {
            if ($this->getMaxIndexLength() < 1024) {
                // Only SQL-based adapters (MariaDB, PostgreSQL) enforce byte-level index length limits
                $this->assertEquals(400, $tooLong['headers']['status-code']);
                $this->assertStringContainsString('Index length is longer than the maximum', $tooLong['body']['message']);
            } else {
                // MongoDB (maxIndexLength=1024) doesn't exceed the limit with 512+512
                $this->assertEquals(202, $tooLong['headers']['status-code']);
            }
        }

        $fulltextArray = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'ft',
            'type' => 'fulltext',
            $this->getIndexAttributesParam() => ['actors'],
        ]);

        $this->assertEquals(400, $fulltextArray['headers']['status-code']);
        $errorMessage = $this->getSupportForAttributes() ? "Creating indexes on array attributes is not currently supported." : "There is already a fulltext index in the collection";
        $this->assertEquals($errorMessage, $fulltextArray['body']['message']);

        if ($this->getSupportForAttributes()) {

            $actorsArray = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), [
                'key' => 'index-actors',
                'type' => 'key',
                $this->getIndexAttributesParam() => ['actors'],
            ]);

            $this->assertEquals(400, $actorsArray['headers']['status-code']);
            $this->assertEquals('Creating indexes on array attributes is not currently supported.', $actorsArray['body']['message']);

            $twoLevelsArray = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), [
                'key' => 'index-ip-actors',
                'type' => 'key',
                $this->getIndexAttributesParam() => ['releaseYear', 'actors'], // 2 levels
                'orders' => ['DESC', 'DESC'],
            ]);

            $this->assertEquals(400, $twoLevelsArray['headers']['status-code']);
            $this->assertEquals('Creating indexes on array attributes is not currently supported.', $twoLevelsArray['body']['message']);

            $unknown = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), [
                'key' => 'index-unknown',
                'type' => 'key',
                $this->getIndexAttributesParam() => ['Unknown'],
            ]);

            $this->assertEquals(400, $unknown['headers']['status-code']);
            $this->assertStringContainsString('\'Unknown\' required for the index could not be found', $unknown['body']['message']);
            $index1 = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), [
                'key' => 'integers-order',
                'type' => 'key',
                $this->getIndexAttributesParam() => ['integers'], // array attribute
                'orders' => ['DESC'], // Check order is removed in API
            ]);

            $this->assertEquals(400, $index1['headers']['status-code']);
            $this->assertEquals('Creating indexes on array attributes is not currently supported.', $index1['body']['message']);

            $index2 = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), [
                'key' => 'integers-size',
                'type' => 'key',
                $this->getIndexAttributesParam() => ['integers2'], // array attribute
            ]);

            $this->assertEquals(400, $index2['headers']['status-code']);
            $this->assertEquals('Creating indexes on array attributes is not currently supported.', $index2['body']['message']);

            if (!$this->getSupportForMultipleFulltextIndexes()) {
                // Some databases only allow one fulltext index per collection
                $this->assertEquals('There is already a fulltext index in the collection', $fulltextReleaseYear['body']['message']);
            } else {
                $this->assertEquals('Attribute "releaseYear" cannot be part of a fulltext index, must be of type string', $fulltextReleaseYear['body']['message']);
            }

            /**
             * Create Indexes by worker
             */
            $this->waitForAllIndexes($databaseId, $collectionId);

            $collectionResponse = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), []);

            $this->assertIsArray($collectionResponse['body']['indexes']);
            $expectedIndexCount = $this->getMaxIndexLength() < 1024 ? 4 : 5; // MongoDB accepts tooLong index
            $this->assertCount($expectedIndexCount, $collectionResponse['body']['indexes']);
            $indexKeys = array_column($collectionResponse['body']['indexes'], 'key');
            $this->assertContains($titleIndex['body']['key'], $indexKeys);
            $this->assertContains($releaseYearIndex['body']['key'], $indexKeys);
            $this->assertContains($releaseWithDate1['body']['key'], $indexKeys);
            $this->assertContains($releaseWithDate2['body']['key'], $indexKeys);

            $this->assertEventually(function () use ($databaseId, $collectionId) {
                $collResp = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId), array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey']
                ]));

                foreach ($collResp['body']['indexes'] as $index) {
                    $this->assertEquals('available', $index['status']);
                }

                return true;
            }, 60000, 500);
        }
    }

    /**
     * Adapters without trigram support have to refuse the type before anything is queued.
     */
    public function testCreateTrigramIndex(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Trigram',
            $this->getSchemaResource() => [
                ['key' => 'title', 'type' => ColumnType::String->value, 'size' => 128],
                ['key' => 'year', 'type' => ColumnType::Integer->value],
            ],
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'titleTrigram',
            'type' => IndexType::Trigram->value,
            $this->getIndexAttributesParam() => ['title'],
        ]);

        $inline = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Trigram Inline',
            $this->getSchemaResource() => [
                ['key' => 'title', 'type' => ColumnType::String->value, 'size' => 128],
            ],
            'indexes' => [
                ['key' => 'titleTrigram', 'type' => IndexType::Trigram->value, 'attributes' => ['title']],
            ],
        ]);

        if (!$this->getSupportForTrigramIndex()) {
            $this->assertEquals(400, $index['headers']['status-code']);
            $this->assertEquals('Trigram indexes are not supported', $index['body']['message']);
            $this->assertEquals(400, $inline['headers']['status-code']);
            $this->assertEquals('Trigram indexes are not supported', $inline['body']['message']);
            return;
        }

        /**
         * Test for SUCCESS
         */
        $this->assertEquals(202, $index['headers']['status-code']);
        $this->waitForIndex($databaseId, $containerId, 'titleTrigram');

        $this->assertEquals(201, $inline['headers']['status-code']);
        $this->assertEquals('available', $inline['body']['indexes'][0]['status']);

        /**
         * Test for FAILURE
         */
        $integer = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'yearTrigram',
            'type' => IndexType::Trigram->value,
            $this->getIndexAttributesParam() => ['year'],
        ]);

        $this->assertEquals(400, $integer['headers']['status-code']);
        $this->assertEquals('Trigram index can only be created on string type attributes', $integer['body']['message']);

        $ordered = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'titleTrigramOrdered',
            'type' => IndexType::Trigram->value,
            $this->getIndexAttributesParam() => ['title'],
            'orders' => ['ASC'],
        ]);

        $this->assertEquals(400, $ordered['headers']['status-code']);
        $this->assertEquals('Trigram indexes do not support orders or lengths', $ordered['body']['message']);
    }

    public function testGetIndexByKeyWithLengths(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->expectNotToPerformAssertions();
            return;
        }
        $data = $this->setupAttributes();
        $databaseId = $data['databaseId'];
        $collectionId = $data['moviesId'];

        // Test case for valid lengths
        $create = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'lengthTestIndex',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['title','description'],
            'lengths' => [128,200]
        ]);
        $this->assertEquals(202, $create['headers']['status-code']);

        // Fetch index and check correct lengths
        $index = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $collectionId, "lengthTestIndex"), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);
        $this->assertEquals(200, $index['headers']['status-code']);
        $this->assertEquals('lengthTestIndex', $index['body']['key']);
        $this->assertEquals([128, 200], $index['body']['lengths']);

        // Test case for array attribute index (should be blocked)
        $create = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'lengthOverrideTestIndex',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['actors'],
            'lengths' => [120],
        ]);
        $this->assertEquals(400, $create['headers']['status-code']);
        $this->assertEquals('Creating indexes on array attributes is not currently supported.', $create['body']['message']);

        // Test case for count of lengths greater than attributes (should throw 400)
        $create = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'lengthCountExceededIndex',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['title'],
            'lengths' => [128, 128]
        ]);
        $this->assertEquals(400, $create['headers']['status-code']);

        // Test case for lengths exceeding total of 768/1024
        $indexLength = 256;
        if (!$this->getSupportForRelationships()) {
            $indexLength = 500;
        }
        $create = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'lengthTooLargeIndex',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['title','description','tagline','actors'],
            'lengths' => [$indexLength, $indexLength, $indexLength, 20],
        ]);

        $this->assertEquals(400, $create['headers']['status-code']);

        // Test case for negative length values
        $create = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'negativeLengthIndex',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['title'],
            'lengths' => [-1]
        ]);
        $this->assertEquals(400, $create['headers']['status-code']);
    }

    /**
     * The engine drops a deleted column from every index that covered it, so the index documents have to
     * follow positionally: the length and the order at the removed column's position go with it, and the
     * ones of the columns that remain stay where they were.
     */
    public function testDeleteIndexedColumn(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Indexed column deletion',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'IndexedColumn',
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        foreach (['first', 'second'] as $key) {
            $column = $this->createAttribute($databaseId, $containerId, ColumnType::String->value, [
                'key' => $key,
                'size' => 128,
                'required' => false,
            ]);

            $this->assertEquals(202, $column['headers']['status-code']);
        }

        $this->waitForAllAttributes($databaseId, $containerId);

        // Equal lengths and equal orders, so that pruning by value cannot pass for pruning by position.
        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'pair',
            'type' => IndexType::Key->value,
            $this->getIndexAttributesParam() => ['first', 'second'],
            'lengths' => [64, 64],
            'orders' => ['ASC', 'ASC'],
        ]);

        $this->assertEquals(202, $index['headers']['status-code']);

        $this->waitForIndex($databaseId, $containerId, 'pair');

        $deleted = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $containerId, '', 'first'), $headers);

        $this->assertEquals(204, $deleted['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $containerId, $headers) {
            $index = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $containerId, 'pair'), $headers);

            $this->assertEquals(200, $index['headers']['status-code']);
            $this->assertEquals(['second'], $index['body'][$this->getIndexAttributesParam()]);
            $this->assertEquals([64], $index['body']['lengths']);
            $this->assertEquals(['ASC'], $index['body']['orders']);
        }, 60000, 500);

        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $containerId), $headers);
    }

    /**
     * An index the engine never created is deleted by its document alone. The delete must not leave it
     * stuck on the index being absent from the schema, since absent is the end state it asks for.
     */
    public function testDeleteFailedIndex(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Failed index deletion',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'FailedIndex',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $column = $this->createAttribute($databaseId, $containerId, ColumnType::String->value, [
            'key' => 'email',
            'size' => 128,
            'required' => false,
        ]);

        $this->assertEquals(202, $column['headers']['status-code']);

        $this->waitForAttribute($databaseId, $containerId, 'email');

        foreach (['first', 'second'] as $record) {
            $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $headers, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => ['email' => 'duplicate@appwrite.io'],
            ]);

            $this->assertEquals(201, $created['headers']['status-code'], $record);
        }

        // A unique index over rows that already hold the same value can only fail, and only in the worker.
        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'uniqueEmail',
            'type' => IndexType::Unique->value,
            $this->getIndexAttributesParam() => ['email'],
        ]);

        $this->assertEquals(202, $index['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $containerId, $headers) {
            $index = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $containerId, 'uniqueEmail'), $headers);

            $this->assertEquals(200, $index['headers']['status-code']);
            $this->assertEquals('failed', $index['body']['status']);
        }, 60000, 500);

        $deleted = $this->client->call(Client::METHOD_DELETE, $this->getIndexUrl($databaseId, $containerId, 'uniqueEmail'), $headers);

        $this->assertEquals(204, $deleted['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $containerId, $headers) {
            $index = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $containerId, 'uniqueEmail'), $headers);

            $this->assertEquals(404, $index['headers']['status-code'], \json_encode($index['body']));
        }, 60000, 500);

        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $containerId), $headers);
    }

    public function testListIndexes(): void
    {
        $data = $this->setupIndexes();
        $databaseId = $data['databaseId'];
        $response = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'queries' => [
                Query::equal('type', ['key'])->toString(),
                Query::limit(2)->toString()
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(2, \count($response['body']['indexes']));
        $response = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'queries' => [
                Query::select(['key'])->toString(),
            ],
        ]);
        $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);
        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateIndexDescription(): void
    {
        if ($this->getSide() === 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Described indexes',
        ]);

        $this->assertEquals(201, $container['headers']['status-code']);

        $containerId = $container['body']['$id'];

        if ($this->getSupportForAttributes()) {
            foreach (['rank', 'score'] as $key) {
                $column = $this->createAttribute($databaseId, $containerId, 'integer', [
                    'key' => $key,
                    'required' => false,
                ]);

                $this->assertEquals(202, $column['headers']['status-code']);
            }

            $this->waitForAllAttributes($databaseId, $containerId);
        }

        /**
         * Test for SUCCESS
         */
        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'rankIndex',
            'type' => IndexType::Key->value,
            $this->getIndexAttributesParam() => ['rank'],
            'description' => 'Sorts the chart by rank',
        ]);

        $this->assertEquals(202, $index['headers']['status-code']);
        $this->assertSame('Sorts the chart by rank', $index['body']['description']);

        $index = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $containerId, 'rankIndex'), $headers);

        $this->assertEquals(200, $index['headers']['status-code']);
        $this->assertSame('Sorts the chart by rank', $index['body']['description']);

        $plain = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'scoreIndex',
            'type' => IndexType::Key->value,
            $this->getIndexAttributesParam() => ['score'],
        ]);

        $this->assertEquals(202, $plain['headers']['status-code']);
        $this->assertSame('', $plain['body']['description']);

        /**
         * Test for FAILURE
         */
        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $headers, [
            'key' => 'tooLong',
            'type' => IndexType::Key->value,
            $this->getIndexAttributesParam() => ['score'],
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $index['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $index['body']['type']);
    }

    public function testCreateDocumentWithCommasInStringArray(): void
    {
        $data = $this->setupAttributes();
        $databaseId = $data['databaseId'];
        $recordId = Id::unique();

        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => $recordId,
            'data' => [
                'title' => 'Commas In Array',
                'releaseYear' => 2024,
                'birthDay' => null,
                'actors' => [
                    'potato,carrot',
                    'apple,orange',
                ],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertSame(['potato,carrot', 'apple,orange'], $created['body']['actors']);

        // The read path is the load-bearing half: it is the only one that goes
        // through the adapter round trip and decodes the stored array.
        $fetched = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId'], $recordId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertSame(['potato,carrot', 'apple,orange'], $fetched['body']['actors']);
    }

    public function testCreateDocumentFloatPrecision(): void
    {
        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            $this->getContainerIdParam() => ID::unique(),
            'name' => 'Float Precision'
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);

        $collectionId = $collection['body']['$id'];

        if ($this->getSupportForAttributes()) {
            $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/float', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ], [
                'key' => 'value',
                'required' => true,
            ]);

            $this->waitForAttribute($databaseId, $collectionId, 'value');
        }

        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            $this->getRecordIdParam() => ID::unique(),
            'data' => [
                'value' => 1234567.123456789,
            ],
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);

        $fetched = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $created['body']['$id']), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertSame(1234567.123456789, $fetched['body']['value']);
    }

    public function testCreateDocument(): void
    {
        $data = $this->setupIndexes();
        $databaseId = $data['databaseId'];
        $document1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Captain America',
                'releaseYear' => 1944,
                'birthDay' => '1975-06-12 14:12:55+02:00',
                'actors' => [
                    'Chris Evans',
                    'Samuel Jackson',
                ]
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $document2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Spider-Man: Far From Home',
                'releaseYear' => 2019,
                'birthDay' => null,
                'actors' => [
                    'Tom Holland',
                    'Zendaya Maree Stoermer',
                    'Samuel Jackson',
                ],
                'integers' => [50,60]
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $document3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Spider-Man: Homecoming',
                'releaseYear' => 2017,
                'birthDay' => '1975-06-12 14:12:55 America/New_York',
                'duration' => 65,
                'actors' => [
                    'Tom Holland',
                    'Zendaya Maree Stoermer',
                ],
                'integers' => [50]
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $document4 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'releaseYear' => 2020, // Missing title, expect an 400 error
                'birthDay' => null // adding null here as documentsdb will require it as for documentsdb this document will be created
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $document1['headers']['status-code']);
        $this->assertEquals($data['moviesId'], $document1['body'][$this->getContainerIdResponseKey()]);
        $this->assertArrayNotHasKey('$collection', $document1['body']);
        $this->assertEquals($databaseId, $document1['body']['$databaseId']);
        $this->assertEquals($document1['body']['title'], 'Captain America');
        $this->assertEquals($document1['body']['releaseYear'], 1944);
        $this->assertIsArray($document1['body']['$permissions']);
        $this->assertCount(3, $document1['body']['$permissions']);
        $this->assertCount(2, $document1['body']['actors']);
        $this->assertEquals($document1['body']['actors'][0], 'Chris Evans');
        $this->assertEquals($document1['body']['actors'][1], 'Samuel Jackson');
        if ($this->getSupportForAttributes()) {
            $this->assertEquals($document1['body']['birthDay'], '1975-06-12T12:12:55.000+00:00');
        } else {
            $this->assertEquals($document1['body']['birthDay'], '1975-06-12 14:12:55+02:00');
        }
        $this->assertTrue(array_key_exists('$sequence', $document1['body']));

        $this->assertIsString($document1['body']['$sequence']);

        $this->assertEquals(201, $document2['headers']['status-code']);
        $this->assertEquals($data['moviesId'], $document2['body'][$this->getContainerIdResponseKey()]);
        $this->assertArrayNotHasKey('$collection', $document2['body']);
        $this->assertEquals($databaseId, $document2['body']['$databaseId']);
        $this->assertEquals($document2['body']['title'], 'Spider-Man: Far From Home');
        $this->assertEquals($document2['body']['releaseYear'], 2019);
        $this->assertEquals($document2['body']['duration'], null);
        $this->assertIsArray($document2['body']['$permissions']);
        $this->assertCount(3, $document2['body']['$permissions']);
        $this->assertCount(3, $document2['body']['actors']);
        $this->assertEquals($document2['body']['actors'][0], 'Tom Holland');
        $this->assertEquals($document2['body']['actors'][1], 'Zendaya Maree Stoermer');
        $this->assertEquals($document2['body']['actors'][2], 'Samuel Jackson');
        $this->assertEquals($document2['body']['birthDay'], null);
        $this->assertEquals($document2['body']['integers'][0], 50);
        $this->assertEquals($document2['body']['integers'][1], 60);
        $this->assertTrue(array_key_exists('$sequence', $document2['body']));

        $this->assertEquals(201, $document3['headers']['status-code']);
        $this->assertEquals($data['moviesId'], $document3['body'][$this->getContainerIdResponseKey()]);
        $this->assertArrayNotHasKey('$collection', $document3['body']);
        $this->assertEquals($databaseId, $document3['body']['$databaseId']);
        $this->assertEquals($document3['body']['title'], 'Spider-Man: Homecoming');
        $this->assertEquals($document3['body']['releaseYear'], 2017);
        $this->assertEquals($document3['body']['duration'], 65);
        $this->assertIsArray($document3['body']['$permissions']);
        $this->assertCount(3, $document3['body']['$permissions']);
        $this->assertCount(2, $document3['body']['actors']);
        $this->assertEquals($document3['body']['actors'][0], 'Tom Holland');
        $this->assertEquals($document3['body']['actors'][1], 'Zendaya Maree Stoermer');
        if ($this->getSupportForAttributes()) {
            $this->assertEquals($document3['body']['birthDay'], '1975-06-12T18:12:55.000+00:00'); // UTC for NY
        } else {
            $this->assertEquals($document1['body']['birthDay'], '1975-06-12 14:12:55+02:00');
        }
        $this->assertTrue(array_key_exists('$sequence', $document3['body']));

        if ($this->getSupportForAttributes()) {
            $this->assertEquals(400, $document4['headers']['status-code']);
        } else {
            $this->assertEquals(201, $document4['headers']['status-code']);
        }
    }

    public function testCreateDocumentInvalidData(): void
    {
        $data = $this->setupIndexes();
        $databaseId = $data['databaseId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $missingId = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $data['moviesId']),
            $headers,
            [
                $this->getRecordIdParam() => null,
                'data' => ['title' => 'Missing ID'],
            ]
        );

        $this->assertEquals(400, $missingId['headers']['status-code']);
        $this->assertEquals(
            $this->getRecordIdParam() === 'documentId' ? Exception::DOCUMENT_MISSING_DATA : Exception::ROW_MISSING_DATA,
            $missingId['body']['type']
        );

        /**
         * Test for FAILURE
         * Omitted `data` (and no documents/rows) or JSON `data: null` must 400,
         * not TypeError 500. DocumentsDB allows empty documents.
         */
        $missingDataCases = [
            [
                $this->getRecordIdParam() => Id::unique(),
            ],
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => null,
            ],
        ];
        $missingDataType = $this->getRecordIdParam() === 'documentId'
            ? Exception::DOCUMENT_MISSING_DATA
            : Exception::ROW_MISSING_DATA;

        foreach ($missingDataCases as $payload) {
            $missingData = $this->client->call(
                Client::METHOD_POST,
                $this->getRecordUrl($databaseId, $data['moviesId']),
                $headers,
                $payload
            );

            $this->assertNotEquals(500, $missingData['headers']['status-code']);
            if ($this->getDatabaseType() === 'documentsdb') {
                $this->assertEquals(201, $missingData['headers']['status-code']);
            } else {
                $this->assertEquals(400, $missingData['headers']['status-code']);
                $this->assertEquals($missingDataType, $missingData['body']['type']);
            }
        }

        $documentId = Id::unique();
        $invalid = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $data['moviesId']),
            $headers,
            [
                $this->getRecordIdParam() => $documentId,
                'data' => \json_encode('not-an-object'),
            ]
        );

        $this->assertEquals(400, $invalid['headers']['status-code']);
        $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $invalid['body']['type']);
        $this->assertStringContainsString('Invalid `data` param', $invalid['body']['message']);
        $this->assertStringContainsString('Value must be a valid JSON object', $invalid['body']['message']);

        $notCreated = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $data['moviesId'], $documentId),
            $headers
        );

        $this->assertEquals(404, $notCreated['headers']['status-code']);

        $invalidList = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $data['moviesId']),
            $headers,
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => \json_encode([]),
            ]
        );

        $this->assertEquals(400, $invalidList['headers']['status-code']);
        $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $invalidList['body']['type']);

        $encodedDocument = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $data['moviesId']),
            $headers,
            [
                $this->getRecordIdParam() => Id::unique(),
                'data' => \json_encode([
                    'title' => 'Encoded object',
                    'releaseYear' => 2000,
                ]),
            ]
        );

        $this->assertEquals(201, $encodedDocument['headers']['status-code']);
        $this->assertEquals('Encoded object', $encodedDocument['body']['title']);

        if ($this->getSide() !== 'server') {
            return;
        }

        $bulkDocumentId = Id::unique();
        $invalidBulk = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $data['moviesId']),
            $headers,
            [
                $this->getRecordResource() => [
                    [
                        '$id' => $bulkDocumentId,
                        'title' => 'Must not be created',
                        'releaseYear' => 2000,
                    ],
                    \json_encode('not-an-object'),
                ],
            ]
        );

        $this->assertEquals(400, $invalidBulk['headers']['status-code']);
        $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $invalidBulk['body']['type']);
        $this->assertStringContainsString('Invalid `' . $this->getRecordResource() . '` param', $invalidBulk['body']['message']);
        $this->assertStringContainsString('Value must be a valid JSON object', $invalidBulk['body']['message']);

        $bulkNotCreated = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $data['moviesId'], $bulkDocumentId),
            $headers
        );

        $this->assertEquals(404, $bulkNotCreated['headers']['status-code']);

        /**
         * Test for SUCCESS
         * Bulk create with only documents/rows (no `data` key) must still work.
         * Use a dedicated collection: movies has a relationship (bulk create is
         * rejected), and books is shared with fulltext search fixtures.
         */
        $bulkCollection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Bulk without data key',
            $this->getSecurityParam() => false,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bulkCollection['headers']['status-code']);
        $bulkCollectionId = $bulkCollection['body']['$id'];

        if ($this->getSupportForAttributes()) {
            $title = $this->createAttribute($databaseId, $bulkCollectionId, 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => false,
            ]);
            $this->assertEquals(202, $title['headers']['status-code']);
            $this->waitForAllAttributes($databaseId, $bulkCollectionId);
        }

        $bulkDocumentId = Id::unique();
        $bulkCreated = $this->client->call(
            Client::METHOD_POST,
            $this->getRecordUrl($databaseId, $bulkCollectionId),
            $headers,
            [
                $this->getRecordResource() => [
                    [
                        '$id' => $bulkDocumentId,
                        'title' => 'Bulk without data key',
                    ],
                ],
            ]
        );

        $this->assertEquals(201, $bulkCreated['headers']['status-code']);
        $this->assertEquals(1, $bulkCreated['body']['total']);
        $this->assertEquals('Bulk without data key', $bulkCreated['body'][$this->getRecordResource()][0]['title']);
    }

    public function testUpsertDocument(): void
    {
        $data = $this->setupIndexes();
        $databaseId = $data['databaseId'];
        $documentId = Id::unique();

        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Thor: Ragnarok',
                'releaseYear' => 2000
            ],
            'permissions' => [
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users()),
            ],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertCount(3, $document['body']['$permissions']);

        $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals('Thor: Ragnarok', $document['body']['title']);

        /**
         * Resubmit same document, nothing to update
         */
        $this->assertIsString($document['body']['$sequence']);

        $upsertData = [
            'title' => 'Thor: Ragnarok',
            'releaseYear' => 2000,
            'integers' => [],
            'birthDay' => null,
            'duration' => null,
            'actors' => [],
            'tagline' => '',
            'description' => '',
        ];
        if ($this->getSupportForRelationships()) {
            $upsertData['starringActors'] = [];
        }
        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => $upsertData,
            'permissions' => [
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users()),
            ],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals('Thor: Ragnarok', $document['body']['title']);
        $this->assertCount(3, $document['body']['$permissions']);

        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Thor: Love and Thunder',
                'releaseYear' => 2000
            ],
            'permissions' => [
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users()),
            ],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals('Thor: Love and Thunder', $document['body']['title']);

        $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals('Thor: Love and Thunder', $document['body']['title']);

        // removing permission to read and delete
        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Thor: Love and Thunder',
                'releaseYear' => 2000
            ],
            'permissions' => [
                Permission::update(Role::users())
            ],
        ]);
        // shouldn't be able to read as no read permission
        $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        switch ($this->getSide()) {
            case 'client':
                $this->assertEquals(404, $document['headers']['status-code']);
                break;
            case 'server':
                $this->assertEquals(200, $document['headers']['status-code']);
                break;
        }
        // shouldn't be able to delete as no delete permission
        $document = $this->client->call(Client::METHOD_DELETE, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        // simulating for the client
        // the document should not be allowed to be deleted as needed downward
        if ($this->getSide() === 'client') {
            $this->assertEquals(401, $document['headers']['status-code']);
        }
        // giving the delete permission
        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Thor: Love and Thunder',
                'releaseYear' => 2000
            ],
            'permissions' => [
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users())
            ],
        ]);
        $document = $this->client->call(Client::METHOD_DELETE, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(204, $document['headers']['status-code']);

        // relationship behaviour - only test on databases that support relationships
        /** @var array<string, mixed>|null $person */
        $person = null;
        /** @var array<string, mixed>|null $library */
        $library = null;
        if ($this->getSupportForRelationships()) {
            $person = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                $this->getContainerIdParam() => 'person-upsert',
                'name' => 'person',
                'permissions' => [
                    Permission::read(Role::users()),
                    Permission::update(Role::users()),
                    Permission::delete(Role::users()),
                    Permission::create(Role::users()),
                ],
                $this->getSecurityParam() => true,
            ]);

            $this->assertEquals(201, $person['headers']['status-code']);

            $library = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                $this->getContainerIdParam() => 'library-upsert',
                'name' => 'library',
                'permissions' => [
                    Permission::read(Role::users()),
                    Permission::update(Role::users()),
                    Permission::create(Role::users()),
                    Permission::delete(Role::users()),
                ],
                $this->getSecurityParam() => true,
            ]);

            $this->assertEquals(201, $library['headers']['status-code']);

            $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $person['body']['$id']) . '/string', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'fullName',
                'size' => 255,
                'required' => false,
            ]);

            $this->waitForAttribute($databaseId, $person['body']['$id'], 'fullName');

            $relation = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $person['body']['$id']) . '/relationship', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                $this->getRelatedIdParam() => 'library-upsert',
                'type' => RelationshipType::OneToOne->value,
                'key' => 'library',
                'twoWay' => true,
                'onDelete' => RelationshipDeleteAction::Cascade->value,
            ]);

            $this->waitForAttribute($databaseId, $person['body']['$id'], 'library');

            $libraryName = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $library['body']['$id']) . '/string', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'libraryName',
                'size' => 255,
                'required' => true,
            ]);

            $this->waitForAttribute($databaseId, $library['body']['$id'], 'libraryName');

            $this->assertEquals(202, $libraryName['headers']['status-code']);

            // upserting values
            $documentId = Id::unique();
            $person1 = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $person['body']['$id'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'data' => [
                    'library' => [
                        '$id' => 'library1',
                        '$permissions' => [
                            Permission::read(Role::users()),
                            Permission::update(Role::users()),
                            Permission::delete(Role::users()),
                        ],
                        'libraryName' => 'Library 1',
                    ],
                ],
                'permissions' => [
                    Permission::read(Role::users()),
                    Permission::update(Role::users()),
                    Permission::delete(Role::users()),
                ]
            ]);

            $this->assertEquals('Library 1', $person1['body']['library']['libraryName']);
            $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::select(['fullName', 'library.*'])->toString(),
                    Query::equal('library', ['library1'])->toString(),
                ],
            ]);

            $this->assertEquals(1, $documents['body']['total']);
            $this->assertEquals('Library 1', $documents['body'][$this->getRecordResource()][0]['library']['libraryName']);


            $person1 = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $person['body']['$id'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'data' => [
                    'library' => [
                        '$id' => 'library1',
                        '$permissions' => [
                            Permission::read(Role::users()),
                            Permission::update(Role::users()),
                            Permission::delete(Role::users()),
                        ],
                        'libraryName' => 'Library 2',
                    ],
                ],
                'permissions' => [
                    Permission::read(Role::users()),
                    Permission::update(Role::users()),
                    Permission::delete(Role::users()),
                ]
            ]);

            // data should get updated
            $this->assertEquals('Library 2', $person1['body']['library']['libraryName']);
            $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::select(['fullName', 'library.*'])->toString(),
                    Query::equal('library', ['library1'])->toString(),
                ],
            ]);

            $this->assertEquals(1, $documents['body']['total']);
            $this->assertEquals('Library 2', $documents['body'][$this->getRecordResource()][0]['library']['libraryName']);


            // data should get added
            $person1 = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $person['body']['$id'], Id::unique()), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'data' => [
                    'library' => [
                        '$id' => 'library2',
                        '$permissions' => [
                            Permission::read(Role::users()),
                            Permission::update(Role::users()),
                            Permission::delete(Role::users()),
                        ],
                        'libraryName' => 'Library 2',
                    ],
                ],
                'permissions' => [
                    Permission::read(Role::users()),
                    Permission::update(Role::users()),
                    Permission::delete(Role::users()),
                ]
            ]);

            $this->assertEquals('Library 2', $person1['body']['library']['libraryName']);
            $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::select(['fullName', 'library.*'])->toString()
                ],
            ]);
            $this->assertEquals(2, $documents['body']['total']);
        }

        // test without passing permissions
        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Thor: Ragnarok',
                'releaseYear' => 2000
            ]
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals('Thor: Ragnarok', $document['body']['title']);

        $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $document['headers']['status-code']);

        $deleteResponse = $this->client->call(Client::METHOD_DELETE, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(204, $deleteResponse['headers']['status-code']);

        if ($this->getSide() === 'client') {
            // Skipped on server side: Creating a document with no permissions results in an empty permissions array, whereas on client side it assigns permissions to the current user

            // test without passing permissions
            $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'data' => [
                    'title' => 'Thor: Ragnarok',
                    'releaseYear' => 2000
                ]
            ]);

            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertEquals('Thor: Ragnarok', $document['body']['title']);
            $this->assertCount(3, $document['body']['$permissions']);
            $permissionsCreated = $document['body']['$permissions'];
            // checking the default created permission
            $defaultPermission = [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id']))
            ];
            // ignoring the order of the permission and checking the permissions
            $this->assertEqualsCanonicalizing($defaultPermission, $permissionsCreated);

            $document = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id']
            ], $this->getHeaders()));

            $this->assertEquals(200, $document['headers']['status-code']);

            // updating the created doc
            $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'data' => [
                    'title' => 'Thor: Ragnarok',
                    'releaseYear' => 2002
                ]
            ]);
            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertEquals('Thor: Ragnarok', $document['body']['title']);
            $this->assertEquals(2002, $document['body']['releaseYear']);
            $this->assertCount(3, $document['body']['$permissions']);
            $this->assertEquals($permissionsCreated, $document['body']['$permissions']);

            // removing the delete permission
            $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'data' => [
                    'title' => 'Thor: Ragnarok',
                    'releaseYear' => 2002
                ],
                'permissions' => [
                    Permission::update(Role::user($this->getUser()['$id']))
                ]
            ]);
            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertEquals('Thor: Ragnarok', $document['body']['title']);
            $this->assertEquals(2002, $document['body']['releaseYear']);
            $this->assertCount(1, $document['body']['$permissions']);

            $deleteResponse = $this->client->call(Client::METHOD_DELETE, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id']
            ], $this->getHeaders()));

            $this->assertEquals(401, $deleteResponse['headers']['status-code']);

            // giving the delete permission
            $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'data' => [
                    'title' => 'Thor: Ragnarok',
                    'releaseYear' => 2002
                ],
                'permissions' => [
                    Permission::update(Role::user($this->getUser()['$id'])),
                    Permission::delete(Role::user($this->getUser()['$id']))
                ]
            ]);
            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertEquals('Thor: Ragnarok', $document['body']['title']);
            $this->assertEquals(2002, $document['body']['releaseYear']);
            $this->assertCount(2, $document['body']['$permissions']);

            $deleteResponse = $this->client->call(Client::METHOD_DELETE, $this->getRecordUrl($databaseId, $data['moviesId'], $documentId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id']
            ], $this->getHeaders()));

            $this->assertEquals(204, $deleteResponse['headers']['status-code']);

            // upsertion for the related document without passing permissions - only for databases that support relationships
            if ($this->getSupportForRelationships() && $person !== null && $library !== null) {
                // data should get added
                $newPersonId = Id::unique();
                $personNoPerm = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $person['body']['$id'], $newPersonId), array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()), [
                    'data' => [
                        'library' => [
                            '$id' => 'library3',
                            'libraryName' => 'Library 3',
                        ],
                    ],
                ]);

                $this->assertEquals('Library 3', $personNoPerm['body']['library']['libraryName']);
                $this->assertCount(3, $personNoPerm['body']['library']['$permissions']);
                $this->assertCount(3, $personNoPerm['body']['$permissions']);
                $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()), [
                    'queries' => [
                        Query::select(['fullName', 'library.*'])->toString()
                    ],
                ]);
                $this->assertGreaterThanOrEqual(1, $documents['body']['total']);
                $recordResource = $this->getRecordResource();
                $documentsDetails = $documents['body'][$recordResource];
                foreach ($documentsDetails as $doc) {
                    $this->assertCount(3, $doc['$permissions']);
                }
                $found = false;
                foreach ($documents['body'][$recordResource] as $doc) {
                    if (isset($doc['library']['libraryName']) && $doc['library']['libraryName'] === 'Library 3') {
                        $found = true;
                        break;
                    }
                }
                $this->assertTrue($found, 'Library 3 should be present in the upserted documents.');

                // Fetch the related library and assert on its permissions (should be default/inherited)
                $library3 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $library['body']['$id'], 'library3'), array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()));

                $this->assertEquals(200, $library3['headers']['status-code']);
                $this->assertEquals('Library 3', $library3['body']['libraryName']);
                $this->assertArrayHasKey('$permissions', $library3['body']);
                $this->assertCount(3, $library3['body']['$permissions']);
                $this->assertNotEmpty($library3['body']['$permissions']);

                // Readonly attributes are ignored
                $personNoPerm = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $person['body']['$id'], $newPersonId), array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()), [
                    'data' => [
                        '$id' => 'some-other-id',
                        $this->getContainerIdResponseKey() => 'some-other-collection',
                        '$databaseId' => 'some-other-database',
                        '$createdAt' => '2024-01-01T00:00:00Z',
                        '$updatedAt' => '2024-01-01T00:00:00Z',
                        'library' => [
                            '$id' => 'library3',
                            'libraryName' => 'Library 3',
                            '$createdAt' => '2024-01-01T00:00:00Z',
                            '$updatedAt' => '2024-01-01T00:00:00Z',
                        ],
                    ],
                ]);

                $update = $personNoPerm;
                $update['body']['$id'] = 'random';
                $update['body']['$sequence'] = 123;
                $update['body']['$databaseId'] = 'random';
                $update['body'][$this->getContainerIdResponseKey()] = 'random';
                $update['body']['$createdAt'] = '2024-01-01T00:00:00.000+00:00';
                $update['body']['$updatedAt'] = '2024-01-01T00:00:00.000+00:00';

                $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $person['body']['$id'], $newPersonId), array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()), [
                    'data' => $update['body']
                ]);

                $this->assertEquals(200, $upserted['headers']['status-code']);
                $this->assertEquals($personNoPerm['body']['$id'], $upserted['body']['$id']);
                $this->assertEquals($personNoPerm['body'][$this->getContainerIdResponseKey()], $upserted['body'][$this->getContainerIdResponseKey()]);
                $this->assertEquals($personNoPerm['body']['$databaseId'], $upserted['body']['$databaseId']);
                $this->assertEquals($personNoPerm['body']['$sequence'], $upserted['body']['$sequence']);
            }
        }
    }

    public function testListDocuments(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];
        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderAsc('releaseYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(1944, $documents['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertEquals(2017, $documents['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertEquals(2019, $documents['body'][$this->getRecordResource()][2]['releaseYear']);
        $this->assertTrue(array_key_exists('$sequence', $documents['body'][$this->getRecordResource()][0]));
        $this->assertTrue(array_key_exists('$sequence', $documents['body'][$this->getRecordResource()][1]));
        $this->assertTrue(array_key_exists('$sequence', $documents['body'][$this->getRecordResource()][2]));
        $this->assertCount(3, $documents['body'][$this->getRecordResource()]);

        foreach ($documents['body'][$this->getRecordResource()] as $document) {
            $this->assertEquals($data['moviesId'], $document[$this->getContainerIdResponseKey()]);
            $this->assertArrayNotHasKey('$collection', $document);
            $this->assertEquals($databaseId, $document['$databaseId']);
        }

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderDesc('releaseYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(1944, $documents['body'][$this->getRecordResource()][2]['releaseYear']);
        $this->assertEquals(2017, $documents['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertEquals(2019, $documents['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertCount(3, $documents['body'][$this->getRecordResource()]);

        // changing description attribute to be null by default instead of empty string
        $patchNull = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $data['moviesId'], 'string', 'description'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'default' => null,
            'required' => false,
        ]);
        // creating a dummy doc with null description
        $document1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Dummy',
                'releaseYear' => 1944,
                'birthDay' => '1975-06-12 14:12:55+02:00',
                'actors' => [
                    'Dummy',
                ],
            ]
        ]);

        $this->assertEquals(201, $document1['headers']['status-code']);
        // fetching docs with cursor after the dummy doc with order attr description which is null
        $documentsPaginated = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::orderAsc('dummy')->toString(),
                Query::cursorAfter(new Document(['$id' => $document1['body']['$id']]))->toString()
            ],
        ]);
        // should throw 400 as the order attr description of the selected doc is null
        $this->assertEquals(400, $documentsPaginated['headers']['status-code']);

        // deleting the dummy doc created
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $document1['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
    }

    public function testCreateQuery(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $documentIds = $data['documentIds'];
        $url = $this->getRecordUrl($databaseId, $data['moviesId']);
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $queries = [
            Query::equal('$id', $documentIds)->toString(),
            Query::limit(10)->toString(),
        ];

        $list = $this->client->call(Client::METHOD_GET, $url, $headers, [
            'queries' => $queries,
        ]);

        $this->assertSame(200, $list['headers']['status-code']);

        $created = $this->client->call(Client::METHOD_POST, $url . '/query', $headers, [
            'queries' => $queries,
        ]);

        $this->assertSame(200, $created['headers']['status-code']);
        $this->assertSame($list['body']['total'], $created['body']['total']);

        $resource = $this->getRecordResource();
        $this->assertSame(
            array_column($list['body'][$resource], '$id'),
            array_column($created['body'][$resource], '$id'),
        );

        $values = $documentIds;
        for ($index = 0; $index < 80; $index++) {
            $values[] = Id::unique();
        }

        $large = $this->client->call(Client::METHOD_POST, $url . '/query', $headers, [
            'queries' => [
                Query::equal('$id', $values)->toString(),
                Query::limit(10)->toString(),
            ],
        ]);

        $this->assertSame(200, $large['headers']['status-code']);
        $this->assertSame($list['body']['total'], $large['body']['total']);
        $this->assertSame(
            array_column($list['body'][$resource], '$id'),
            array_column($large['body'][$resource], '$id'),
        );

        $values = $documentIds;
        while (\count($values) < APP_DATABASE_QUERY_MAX_VALUES) {
            $values[] = Id::unique();
        }
        $longQuery = Query::equal('$id', $values)->toString();
        $this->assertGreaterThan(APP_LIMIT_ARRAY_ELEMENT_SIZE, \strlen($longQuery), 'The query is longer than a listed query may be');

        $long = $this->client->call(Client::METHOD_POST, $url . '/query', $headers, [
            'queries' => [$longQuery, Query::limit(10)->toString()],
        ]);

        $this->assertSame(200, $long['headers']['status-code'], 'A posted query has no length cap');
        $this->assertSame($list['body']['total'], $long['body']['total']);
        $this->assertSame(
            array_column($list['body'][$resource], '$id'),
            array_column($long['body'][$resource], '$id'),
        );

        $longList = $this->client->call(Client::METHOD_GET, $url, $headers, [
            'queries' => [$longQuery],
        ]);

        $this->assertSame(400, $longList['headers']['status-code'], 'A listed query keeps its length cap');
    }

    public function testListDocumentsTotalAcceptsBooleanStrings(): void
    {
        $data = $this->setupDocuments();
        $documentIds = $data['documentIds'];

        foreach (['false' => 0, '0' => 0, 'true' => \count($documentIds), '1' => \count($documentIds)] as $total => $expected) {
            $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['moviesId']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::equal('$id', $documentIds)->toString(),
                ],
                'total' => (string) $total,
            ]);

            $this->assertSame(200, $documents['headers']['status-code']);
            $this->assertCount(\count($documentIds), $documents['body'][$this->getRecordResource()]);
            $this->assertSame($expected, $documents['body']['total'], 'total=' . $total . ' must yield a total of ' . $expected);
        }
    }

    public function testListDocumentsWithCache(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];

        // Filter to setup documents only, since other tests may have created additional docs in this collection.
        $baseQueries = [
            Query::equal('$id', $docIds)->toString(),
            Query::select(['title', 'releaseYear', '$id'])->toString(),
            Query::orderAsc('releaseYear')->toString(),
        ];

        // 1. Using cache with select queries, first request should miss cache.
        $documents1 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $baseQueries,
            'ttl' => 30,
        ]);

        $this->assertEquals(200, $documents1['headers']['status-code']);
        $this->assertEquals(3, $documents1['body']['total']);
        $this->assertCount(3, $documents1['body'][$this->getRecordResource()]);
        $this->assertEquals(1944, $documents1['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertEquals(2017, $documents1['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertEquals(2019, $documents1['body'][$this->getRecordResource()][2]['releaseYear']);
        $this->assertArrayHasKey('title', $documents1['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('releaseYear', $documents1['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('$id', $documents1['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('x-appwrite-cache', $documents1['headers']);
        $this->assertEquals('miss', $documents1['headers']['x-appwrite-cache']);

        // 2. Using cache with same select queries, should return cached results.
        $documents2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $baseQueries,
            'ttl' => 30,
        ]);

        $this->assertEquals(200, $documents2['headers']['status-code']);
        $this->assertSame(3, $documents2['body']['total']);
        $this->assertCount(3, $documents2['body'][$this->getRecordResource()]);
        $this->assertEquals($documents1['body'][$this->getRecordResource()][0]['$id'], $documents2['body'][$this->getRecordResource()][0]['$id']);
        $this->assertEquals($documents1['body'][$this->getRecordResource()][0]['title'], $documents2['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals($documents1['body'][$this->getRecordResource()][0]['releaseYear'], $documents2['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents2['headers']);
        $this->assertEquals('hit', $documents2['headers']['x-appwrite-cache']);

        // 3. Using cache with same select queries but total is false, should return cached results just for documents.
        $documents3 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $baseQueries,
            'ttl' => 30,
            'total' => false,
        ]);

        $this->assertEquals(200, $documents3['headers']['status-code']);
        $this->assertCount(3, $documents3['body'][$this->getRecordResource()]);
        $this->assertEquals($documents3['body'][$this->getRecordResource()][0]['$id'], $documents1['body'][$this->getRecordResource()][0]['$id']);
        $this->assertEquals($documents3['body'][$this->getRecordResource()][0]['title'], $documents1['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals($documents3['body'][$this->getRecordResource()][0]['releaseYear'], $documents1['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertEquals(0, $documents3['body']['total']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents3['headers']);
        $this->assertEquals('hit', $documents3['headers']['x-appwrite-cache']);

        // 4. Using cache with different select queries, should miss cache.
        $documents4 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::select(['title'])->toString(),
                Query::orderAsc('releaseYear')->toString(),
            ],
            'ttl' => 10,
        ]);

        $this->assertEquals(200, $documents4['headers']['status-code']);
        $this->assertEquals(3, $documents4['body']['total']);
        $this->assertCount(3, $documents4['body'][$this->getRecordResource()]);
        $this->assertEquals($documents4['body'][$this->getRecordResource()][0]['title'], $documents1['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals($documents4['body'][$this->getRecordResource()][1]['title'], $documents1['body'][$this->getRecordResource()][1]['title']);
        $this->assertEquals($documents4['body'][$this->getRecordResource()][2]['title'], $documents1['body'][$this->getRecordResource()][2]['title']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents4['headers']);
        $this->assertEquals('miss', $documents4['headers']['x-appwrite-cache']);

        // 5. Not using cache at all
        $documents5 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::select(['title', 'releaseYear', '$id'])->toString(),
                Query::orderAsc('releaseYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents5['headers']['status-code']);
        $this->assertCount(3, $documents5['body'][$this->getRecordResource()]);
        $this->assertEquals(1944, $documents5['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertArrayNotHasKey('x-appwrite-cache', $documents5['headers']);

        sleep(10);

        // 6. Using cache with same select queries but passed ttl time, should miss cache.
        $documents6 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $baseQueries,
            'ttl' => 10,
        ]);

        $this->assertEquals(200, $documents6['headers']['status-code']);
        $this->assertCount(3, $documents6['body'][$this->getRecordResource()]);
        $this->assertArrayHasKey('title', $documents6['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('releaseYear', $documents6['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('$id', $documents6['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('x-appwrite-cache', $documents6['headers']);
        $this->assertEquals('miss', $documents6['headers']['x-appwrite-cache']);
    }

    public function testListDocumentsCacheBustedByAttributeChange(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];

        // Use different select queries from testListDocumentsWithCache to avoid cache key collision.
        $queries = [
            Query::equal('$id', $docIds)->toString(),
            Query::select(['title', '$id'])->toString(),
            Query::orderAsc('$createdAt')->toString(),
        ];

        // 1. First request should miss cache.
        $documents1 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents1['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents1['headers']);
        $this->assertEquals('miss', $documents1['headers']['x-appwrite-cache']);

        // 2. Same request should hit cache.
        $documents2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents2['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents2['headers']);
        $this->assertEquals('hit', $documents2['headers']['x-appwrite-cache']);

        // 3. Add a new attribute to the collection, which updates the collection's $updatedAt.
        $attribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $data['moviesId']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'cacheTestAttr',
            'size' => 64,
            'required' => false,
        ]);

        $this->assertEquals(202, $attribute['headers']['status-code']);

        // Wait for the attribute to be ready
        $this->waitForAttribute($databaseId, $data['moviesId'], 'cacheTestAttr');

        // 4. Same request should now miss cache because collection $updatedAt changed.
        $documents3 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents3['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents3['headers']);
        $this->assertEquals('miss', $documents3['headers']['x-appwrite-cache']);
    }

    public function testListDocumentsCacheBustedByPermissionChange(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Cache Permissions',
            'permissions' => [
                Permission::read(Role::any()),
            ],
            $this->getSchemaResource() => [
                ['key' => 'title', 'type' => ColumnType::String->value, 'size' => 64],
            ],
        ]);

        $this->assertSame(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $record = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'Cached'],
        ]);

        $this->assertSame(201, $record['headers']['status-code']);

        $list = fn (): array => $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'ttl' => 300,
        ]);

        $this->assertSame('miss', $list()['headers']['x-appwrite-cache']);
        $this->assertSame('hit', $list()['headers']['x-appwrite-cache']);

        $update = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Cache Permissions',
            'permissions' => [
                Permission::read(Role::users()),
            ],
        ]);

        $this->assertSame(200, $update['headers']['status-code']);

        $changed = $list();
        $this->assertSame(200, $changed['headers']['status-code']);
        $this->assertSame('miss', $changed['headers']['x-appwrite-cache']);

        $update = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $containerId), $headers, [
            'name' => 'Cache Permissions',
            'permissions' => [
                Permission::read(Role::users()),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);

        $changed = $list();
        $this->assertSame(200, $changed['headers']['status-code']);
        $this->assertSame('miss', $changed['headers']['x-appwrite-cache']);
    }

    public function testListDocumentsCacheBustedByDocumentPermissionChange(): void
    {
        if ($this->getSide() !== 'client') {
            $this->markTestSkipped('API keys read past document permissions, so only a client caller can lose read access');
        }

        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $readable = [Permission::read(Role::user($this->getUser()['$id']))];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Cache Document Permissions',
            'permissions' => [],
            $this->getSecurityParam() => true,
            $this->getSchemaResource() => [
                ['key' => 'title', 'type' => ColumnType::String->value, 'size' => 64],
            ],
        ]);

        $this->assertSame(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $record = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'Cached'],
            'permissions' => $readable,
        ]);

        $this->assertSame(201, $record['headers']['status-code']);
        $recordId = $record['body']['$id'];

        $list = fn (): array => $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'ttl' => 300,
        ]);

        $revocations = [
            'update' => fn (): array => $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $containerId, $recordId), $headers, [
                'permissions' => [],
            ]),
            'bulk update' => fn (): array => $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $containerId), $headers, [
                'data' => ['$permissions' => []],
            ]),
            'transaction' => function () use ($headers, $databaseId, $containerId, $recordId): array {
                $transaction = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $headers);
                $this->assertSame(201, $transaction['headers']['status-code']);
                $transactionId = $transaction['body']['$id'];

                $staged = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $containerId, $recordId), $headers, [
                    'permissions' => [],
                    'transactionId' => $transactionId,
                ]);
                $this->assertSame(200, $staged['headers']['status-code']);

                return $this->client->call(Client::METHOD_PATCH, $this->getTransactionUrl($transactionId), $headers, [
                    'commit' => true,
                ]);
            },
            'upsert' => fn (): array => $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $containerId, $recordId), $headers, [
                'data' => ['title' => 'Cached'],
                'permissions' => [],
            ]),
            'bulk upsert' => fn (): array => $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $containerId), $headers, [
                $this->getRecordResource() => [
                    ['$id' => $recordId, 'title' => 'Cached', '$permissions' => []],
                ],
            ]),
            'transaction bulk upsert' => function () use ($headers, $databaseId, $containerId, $recordId): array {
                $transaction = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $headers);
                $this->assertSame(201, $transaction['headers']['status-code']);
                $transactionId = $transaction['body']['$id'];

                $staged = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $containerId), $headers, [
                    $this->getRecordResource() => [
                        ['$id' => $recordId, 'title' => 'Cached', '$permissions' => []],
                    ],
                    'transactionId' => $transactionId,
                ]);
                $this->assertSame(200, $staged['headers']['status-code']);

                return $this->client->call(Client::METHOD_PATCH, $this->getTransactionUrl($transactionId), $headers, [
                    'commit' => true,
                ]);
            },
        ];

        foreach ($revocations as $revocation => $revoke) {
            $grant = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $containerId, $recordId), $headers, [
                'permissions' => $readable,
            ]);
            $this->assertSame(200, $grant['headers']['status-code']);

            /**
             * Test for SUCCESS
             */
            $this->assertSame('miss', $list()['headers']['x-appwrite-cache'], $revocation);
            $cached = $list();
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache'], $revocation);
            $this->assertSame(1, $cached['body']['total'], $revocation);
            $this->assertSame($recordId, $cached['body'][$this->getRecordResource()][0]['$id'], $revocation);

            $revoked = $revoke();
            $this->assertSame(200, $revoked['headers']['status-code'], $revocation);

            /**
             * Test for FAILURE
             */
            $denied = $list();
            $this->assertSame(200, $denied['headers']['status-code'], $revocation);
            $this->assertSame('miss', $denied['headers']['x-appwrite-cache'], $revocation);
            $this->assertSame(0, $denied['body']['total'], $revocation);
            $this->assertSame([], $denied['body'][$this->getRecordResource()], $revocation);
        }
    }

    public function testListDocumentsCachedWithoutSelectQuery(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];

        // No Query::select(...) at all — ttl alone should enable caching.
        $queries = [
            Query::equal('$id', $docIds)->toString(),
            Query::orderAsc('releaseYear')->toString(),
        ];

        // 1. First request populates the cache.
        $documents1 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 60,
        ]);

        $this->assertEquals(200, $documents1['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents1['headers']);
        $this->assertEquals('miss', $documents1['headers']['x-appwrite-cache']);

        // 2. Same request hits cache — proves the gate is ttl > 0, not the presence of a select query.
        $documents2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 60,
        ]);

        $this->assertEquals(200, $documents2['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $documents2['headers']);
        $this->assertEquals('hit', $documents2['headers']['x-appwrite-cache']);
        $this->assertSame(
            $documents1['body'][$this->getRecordResource()],
            $documents2['body'][$this->getRecordResource()]
        );
    }

    public function testListDocumentsCachePurgedByUpdate(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];

        // Use different select queries from other cache tests to avoid cache key collision.
        $queries = [
            Query::equal('$id', $docIds)->toString(),
            Query::select(['title', 'tagline', '$id'])->toString(),
            Query::orderAsc('$createdAt')->toString(),
        ];

        // 1. First request populates the cache.
        $documents1 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents1['headers']['status-code']);
        $this->assertEquals('miss', $documents1['headers']['x-appwrite-cache']);

        // 2. Same request hits cache.
        $documents2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents2['headers']['status-code']);
        $this->assertEquals('hit', $documents2['headers']['x-appwrite-cache']);

        // 3. Update the collection/table with purge=true to invalidate all cached list responses.
        $update = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'name' => 'Movies',
            'enabled' => true,
            $this->getSecurityParam() => true,
            'purge' => true,
        ]);

        $this->assertEquals(200, $update['headers']['status-code']);

        // 4. Same request should now miss cache because purge=true cleared the hash.
        $documents3 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents3['headers']['status-code']);
        $this->assertEquals('miss', $documents3['headers']['x-appwrite-cache']);

        // 5. Re-reading without purge should hit the freshly populated cache.
        $documents4 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents4['headers']['status-code']);
        $this->assertEquals('hit', $documents4['headers']['x-appwrite-cache']);

        // 6. Update without purge=true must NOT invalidate the cache.
        $update2 = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'name' => 'Movies',
            'enabled' => true,
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(200, $update2['headers']['status-code']);

        $documents5 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => $queries,
            'ttl' => 300,
        ]);

        $this->assertEquals(200, $documents5['headers']['status-code']);
        $this->assertEquals('hit', $documents5['headers']['x-appwrite-cache']);
    }

    public function testGetDocument(): void
    {
        $data = $this->getDocumentsList();
        $databaseId = $data['databaseId'];
        foreach ($data[$this->getRecordResource()] as $document) {
            $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $document[$this->getContainerIdResponseKey()], $document['$id']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($response['body']['$id'], $document['$id']);
            $this->assertEquals($document[$this->getContainerIdResponseKey()], $response['body'][$this->getContainerIdResponseKey()]);
            $this->assertArrayNotHasKey('$collection', $response['body']);
            $this->assertEquals($document['$databaseId'], $response['body']['$databaseId']);
            $this->assertEquals($response['body']['title'], $document['title']);
            $this->assertEquals($response['body']['releaseYear'], $document['releaseYear']);
            $this->assertEquals($response['body']['$permissions'], $document['$permissions']);
            $this->assertEquals($response['body']['birthDay'], $document['birthDay']);
            $this->assertTrue(array_key_exists('$sequence', $response['body']));
            $this->assertFalse(array_key_exists('$tenant', $response['body']));
        }
    }

    public function testGetDocumentCacheEmpty(): void
    {
        $databaseId = $this->setupDatabase()['databaseId'];

        // Dedicated collection so the inserted document cannot change the
        // document counts asserted by the shared movies-collection tests.
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'CacheEmpty',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $containerId = $collection['body']['$id'];

        if ($this->getSupportForAttributes()) {
            $this->createAttribute($databaseId, $containerId, 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => false,
            ]);
            $this->waitForAttribute($databaseId, $containerId, 'title');
        }

        $documentId = Id::unique();

        // Read a document that does not exist yet -> negatively caches the miss.
        $missing = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $missing['headers']['status-code']);

        // Create that same id. This must purge the cached "not found".
        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => $documentId,
            'data' => [
                'title' => 'Cached Empty',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertEquals($documentId, $created['body']['$id']);

        // The freshly created document must be visible right away. Without cache
        // invalidation on create this would still return 404 from the marker.
        $fetched = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertEquals($documentId, $fetched['body']['$id']);
        $this->assertEquals('Cached Empty', $fetched['body']['title']);
    }

    public function testGetDocumentWithQueries(): void
    {
        $data = $this->getDocumentsList();
        $databaseId = $data['databaseId'];
        $document = $data[$this->getRecordResource()][0];

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $document[$this->getContainerIdResponseKey()], $document['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($document['title'], $response['body']['title']);
        $this->assertEquals($document['releaseYear'], $response['body']['releaseYear']);
        $this->assertArrayHasKey('birthDay', $response['body']);
        $this->assertArrayHasKey('$sequence', $response['body']);

        // Query by sequence on get single document route
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $document[$this->getContainerIdResponseKey()], $document['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['title', 'releaseYear', '$id', '$sequence'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testQueryBySequenceType(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $data['documentIds'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThan(0, count($documents['body'][$this->getRecordResource()]));

        $sequence = $documents['body'][$this->getRecordResource()][0]['$sequence'];
        $this->assertIsString($sequence);

        // Query with string $sequence value (supported by all adapters)
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$sequence', [$sequence])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body'][$this->getRecordResource()]);
        $this->assertIsString($response['body'][$this->getRecordResource()][0]['$sequence']);
        $this->assertSame($sequence, $response['body'][$this->getRecordResource()][0]['$sequence']);

        // Query with int $sequence value (supported by SQL adapters, rejected by MongoDB)
        $intSequence = (int)$sequence;
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$sequence', [$intSequence])->toString(),
            ],
        ]);

        $adapter = getenv('_APP_DB_ADAPTER');
        if ($adapter === 'mongodb' || !$this->getSupportForAttributes()) {
            $this->assertEquals(400, $response['headers']['status-code']);
        } else {
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertCount(1, $response['body'][$this->getRecordResource()]);
            $this->assertIsString($response['body'][$this->getRecordResource()][0]['$sequence']);
        }
    }

    public function testListDocumentsAfterPagination(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];
        /**
         * Test after without order.
         */
        $base = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
            ],
        ]);

        $this->assertEquals(200, $base['headers']['status-code']);
        $this->assertEquals('Captain America', $base['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals('Spider-Man: Far From Home', $base['body'][$this->getRecordResource()][1]['title']);
        $this->assertEquals('Spider-Man: Homecoming', $base['body'][$this->getRecordResource()][2]['title']);
        $this->assertCount(3, $base['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorAfter(new Document(['$id' => $base['body'][$this->getRecordResource()][0]['$id']]))->toString()
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals($base['body'][$this->getRecordResource()][1]['$id'], $documents['body'][$this->getRecordResource()][0]['$id']);
        $this->assertEquals($base['body'][$this->getRecordResource()][2]['$id'], $documents['body'][$this->getRecordResource()][1]['$id']);
        $this->assertCount(2, $documents['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorAfter(new Document(['$id' => $base['body'][$this->getRecordResource()][2]['$id']]))->toString()
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEmpty($documents['body'][$this->getRecordResource()]);

        /**
         * Test with ASC order and after.
         */
        $base = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderAsc('releaseYear')->toString()
            ],
        ]);

        $this->assertEquals(200, $base['headers']['status-code']);
        $this->assertEquals(1944, $base['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertEquals(2017, $base['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertEquals(2019, $base['body'][$this->getRecordResource()][2]['releaseYear']);
        $this->assertCount(3, $base['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorAfter(new Document(['$id' => $base['body'][$this->getRecordResource()][1]['$id']]))->toString(),
                Query::orderAsc('releaseYear')->toString()
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals($base['body'][$this->getRecordResource()][2]['$id'], $documents['body'][$this->getRecordResource()][0]['$id']);
        $this->assertCount(1, $documents['body'][$this->getRecordResource()]);

        /**
         * Test with DESC order and after.
         */
        $base = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderDesc('releaseYear')->toString()
            ],
        ]);

        $this->assertEquals(200, $base['headers']['status-code']);
        $this->assertEquals(1944, $base['body'][$this->getRecordResource()][2]['releaseYear']);
        $this->assertEquals(2017, $base['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertEquals(2019, $base['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertCount(3, $base['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorAfter(new Document(['$id' => $base['body'][$this->getRecordResource()][1]['$id']]))->toString(),
                Query::orderDesc('releaseYear')->toString()
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals($base['body'][$this->getRecordResource()][2]['$id'], $documents['body'][$this->getRecordResource()][0]['$id']);
        $this->assertCount(1, $documents['body'][$this->getRecordResource()]);

        /**
         * Test after with unknown document.
         */
        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);

        $this->assertEquals(400, $documents['headers']['status-code']);

        /**
         * Test null value for cursor
         */

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                '{"method":"cursorAfter","values":[null]}',
            ],
        ]);

        $this->assertEquals(400, $documents['headers']['status-code']);
    }

    public function testListDocumentsBeforePagination(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];
        /**
         * Test before without order.
         */
        $base = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
            ],
        ]);

        $this->assertEquals(200, $base['headers']['status-code']);
        $this->assertEquals('Captain America', $base['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals('Spider-Man: Far From Home', $base['body'][$this->getRecordResource()][1]['title']);
        $this->assertEquals('Spider-Man: Homecoming', $base['body'][$this->getRecordResource()][2]['title']);
        $this->assertCount(3, $base['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorBefore(new Document(['$id' => $base['body'][$this->getRecordResource()][2]['$id']]))->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals($base['body'][$this->getRecordResource()][0]['$id'], $documents['body'][$this->getRecordResource()][0]['$id']);
        $this->assertEquals($base['body'][$this->getRecordResource()][1]['$id'], $documents['body'][$this->getRecordResource()][1]['$id']);
        $this->assertCount(2, $documents['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorBefore(new Document(['$id' => $base['body'][$this->getRecordResource()][0]['$id']]))->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEmpty($documents['body'][$this->getRecordResource()]);

        /**
         * Test with ASC order and before.
         */
        $base = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderAsc('releaseYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $base['headers']['status-code']);
        $this->assertEquals(1944, $base['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertEquals(2017, $base['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertEquals(2019, $base['body'][$this->getRecordResource()][2]['releaseYear']);
        $this->assertCount(3, $base['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorBefore(new Document(['$id' => $base['body'][$this->getRecordResource()][1]['$id']]))->toString(),
                Query::orderAsc('releaseYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals($base['body'][$this->getRecordResource()][0]['$id'], $documents['body'][$this->getRecordResource()][0]['$id']);
        $this->assertCount(1, $documents['body'][$this->getRecordResource()]);

        /**
         * Test with DESC order and before.
         */
        $base = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderDesc('releaseYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $base['headers']['status-code']);
        $this->assertEquals(1944, $base['body'][$this->getRecordResource()][2]['releaseYear']);
        $this->assertEquals(2017, $base['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertEquals(2019, $base['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertCount(3, $base['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::cursorBefore(new Document(['$id' => $base['body'][$this->getRecordResource()][1]['$id']]))->toString(),
                Query::orderDesc('releaseYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals($base['body'][$this->getRecordResource()][0]['$id'], $documents['body'][$this->getRecordResource()][0]['$id']);
        $this->assertCount(1, $documents['body'][$this->getRecordResource()]);
    }

    public function testListDocumentsWithJoinPagesPastAnUnreadableCursor(): void
    {
        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $userId = $this->getUser()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $posts = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Cursor posts',
            $this->getSecurityParam() => true,
            'permissions' => [Permission::create(Role::user($userId))],
        ]);
        $this->assertSame(201, $posts['headers']['status-code']);
        $postsId = $posts['body']['$id'];

        $authors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Cursor authors',
            $this->getSecurityParam() => false,
            'permissions' => [Permission::read(Role::user($userId))],
        ]);
        $this->assertSame(201, $authors['headers']['status-code']);
        $authorsId = $authors['body']['$id'];

        $this->createAttribute($databaseId, $postsId, 'string', ['key' => 'title', 'size' => 128, 'required' => false]);
        $this->createAttribute($databaseId, $postsId, 'string', ['key' => 'authorId', 'size' => 36, 'required' => false]);
        $this->createAttribute($databaseId, $authorsId, 'string', ['key' => 'name', 'size' => 128, 'required' => false]);
        $this->waitForAttribute($databaseId, $postsId, 'title');
        $this->waitForAttribute($databaseId, $postsId, 'authorId');
        $this->waitForAttribute($databaseId, $authorsId, 'name');

        $author = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $authorsId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Author'],
        ]);
        $this->assertSame(201, $author['headers']['status-code']);

        $postIds = [];
        foreach (['Post 1' => $userId, 'Post 2' => 'someone-else', 'Post 3' => $userId, 'Post 4' => $userId] as $title => $reader) {
            $post = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $postsId), $headers, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => ['title' => $title, 'authorId' => $author['body']['$id']],
                'permissions' => [Permission::read(Role::user($reader))],
            ]);
            $this->assertSame(201, $post['headers']['status-code']);
            $postIds[$title] = $post['body']['$id'];
        }

        $list = fn (string $cursor): array => $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $postsId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::join($authorsId, 'author', [Query::on('authorId', '$id')])->toString(),
                Query::select(['authorId'])->toString(),
                Query::orderAsc('title')->toString(),
                Query::cursorAfter(new Document(['$id' => $cursor]))->toString(),
            ],
        ]);

        $page = $list($postIds['Post 1']);
        $this->assertSame(200, $page['headers']['status-code'], 'a select without the order attribute must not break the next page');
        $this->assertSame(
            $this->getSide() === 'client'
                ? [$postIds['Post 3'], $postIds['Post 4']]
                : [$postIds['Post 2'], $postIds['Post 3'], $postIds['Post 4']],
            \array_column($page['body'][$this->getRecordResource()], '$id'),
        );

        $page = $list($postIds['Post 2']);
        if ($this->getSide() === 'client') {
            // The cursor's order values come from the document it names: paging from one the caller cannot
            // read would reveal that it exists and where it sorts, so it is answered as not found.
            $this->assertSame(400, $page['headers']['status-code'], 'a cursor the caller cannot read is not found');
            $this->assertSame('general_cursor_not_found', $page['body']['type']);
        } else {
            $this->assertSame(200, $page['headers']['status-code'], 'API keys and the console page past any document');
            $this->assertSame(
                [$postIds['Post 3'], $postIds['Post 4']],
                \array_column($page['body'][$this->getRecordResource()], '$id'),
            );
        }
    }

    public function testListDocumentsRejectsOrderByRelationshipWithoutColumn(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('Relationships are not supported by this database adapter');
        }

        $data = $this->setupDocuments();

        foreach ([Query::orderAsc('starringActors'), Query::orderDesc('starringActors')] as $order) {
            $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['moviesId']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [$order->toString()],
            ]);

            $this->assertSame(400, $documents['headers']['status-code'], \json_encode($documents['body']));
            $this->assertSame(Exception::GENERAL_QUERY_INVALID, $documents['body']['type']);
            $this->assertStringContainsString('starringActors', $documents['body']['message']);
        }
    }

    public function testListDocumentsLimitAndOffset(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $docIds = $data['documentIds'];
        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderAsc('releaseYear')->toString(),
                Query::limit(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(1944, $documents['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertCount(1, $documents['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $docIds)->toString(),
                Query::orderAsc('releaseYear')->toString(),
                Query::limit(2)->toString(),
                Query::offset(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(2017, $documents['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertEquals(2019, $documents['body'][$this->getRecordResource()][1]['releaseYear']);
        $this->assertCount(2, $documents['body'][$this->getRecordResource()]);
    }

    public function testDocumentsListQueries(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::search('title', 'Captain America')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(1944, $documents['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertGreaterThanOrEqual(1, count($documents['body'][$this->getRecordResource()]));

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', [$documents['body'][$this->getRecordResource()][0]['$id']])->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(1944, $documents['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertCount(1, $documents['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::search('title', 'Homecoming')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(2017, $documents['body'][$this->getRecordResource()][0]['releaseYear']);
        $this->assertGreaterThanOrEqual(1, count($documents['body'][$this->getRecordResource()]));

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::search('title', 'spider')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, count($documents['body'][$this->getRecordResource()]));
        $releaseYears = array_column($documents['body'][$this->getRecordResource()], 'releaseYear');
        $this->assertContains(2019, $releaseYears);
        $this->assertContains(2017, $releaseYears);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                '{"method":"contains","attribute":"title","values":[bad]}'
            ],
        ]);

        $this->assertEquals(400, $documents['headers']['status-code']);
        $this->assertEquals('Invalid query: Syntax error', $documents['body']['message']);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('title', ['spi'])->toString(), // like query
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, $documents['body']['total']);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('releaseYear', [1944])->toString(),
            ],
        ]);

        $this->assertGreaterThanOrEqual(1, count($documents['body'][$this->getRecordResource()]));
        $this->assertEquals('Captain America', $documents['body'][$this->getRecordResource()][0]['title']);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::notEqual('releaseYear', 1944)->toString(),
            ],
        ]);

        $this->assertGreaterThanOrEqual(2, count($documents['body'][$this->getRecordResource()]));

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::greaterThan('$createdAt', '1976-06-12')->toString(),
            ],
        ]);

        $this->assertGreaterThanOrEqual(3, count($documents['body'][$this->getRecordResource()]));

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::lessThan('$createdAt', '1976-06-12')->toString(),
            ],
        ]);

        $this->assertCount(0, $documents['body'][$this->getRecordResource()]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('actors', ['Tom Holland', 'Samuel Jackson'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThanOrEqual(3, $documents['body']['total']);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('actors', ['Tom'])->toString(), // Full-match not like
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);

        // for tablesdb/legacy it is full match , for docsdb inner pattern is matched
        if ($this->getSupportForAttributes()) {
            $this->assertEquals(0, $documents['body']['total']);
        } else {
            $this->assertGreaterThan(0, $documents['body']['total']);
        }

        if ($this->getSupportForAttributes()) {
            $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::greaterThan('birthDay', '16/01/2024 12:00:00AM')->toString(),
                ],
            ]);

            $this->assertEquals(400, $documents['headers']['status-code']);
            $this->assertEquals('Invalid query: Query value is invalid for attribute "birthDay"', $documents['body']['message']);

            $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::greaterThan('birthDay', '1960-01-01 10:10:10+02:30')->toString(),
                ],
            ]);

            $this->assertEquals(200, $documents['headers']['status-code']);
            $this->assertGreaterThanOrEqual(2, count($documents['body'][$this->getRecordResource()]));
            $birthDays = array_column($documents['body'][$this->getRecordResource()], 'birthDay');
            $this->assertContains('1975-06-12T12:12:55.000+00:00', $birthDays);
            $this->assertContains('1975-06-12T18:12:55.000+00:00', $birthDays);
        }


        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::isNull('integers')->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $documents['body']['total']);

        /**
         * Test for Failure
         */
        $conditions = [];

        for ($i = 0; $i < APP_DATABASE_QUERY_MAX_VALUES + 1; $i++) {
            $conditions[] = $i;
        }

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('releaseYear', $conditions)->toString(),
            ],
        ]);
        $this->assertEquals(400, $documents['headers']['status-code']);
        $this->assertEquals('Invalid query: Query on attribute has greater than '.APP_DATABASE_QUERY_MAX_VALUES.' values: releaseYear', $documents['body']['message']);

        $value = '';

        for ($i = 0; $i < 101; $i++) {
            $value .= "[" . $i . "] Too long title to cross 2k chars query limit ";
        }

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::search('title', $value)->toString(),
            ],
        ]);

        // Todo: Not sure what to do we with Query length Test VS old? JSON validator will fails if query string will be truncated?
        //$this->assertEquals(400, $documents['headers']['status-code']);

        // Todo: Disabled for CL - Uncomment after ProxyDatabase cleanup for find method
        // $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
        //     'content-type' => 'application/json',
        //     'x-appwrite-project' => $this->getProject()['$id'],
        // ], $this->getHeaders()), [
        //     'queries' => [
        //         Query::search('actors', 'Tom')->toString(),
        //     ],
        // ]);
        // $this->assertEquals(400, $documents['headers']['status-code']);
        // $this->assertEquals('Invalid query: Cannot query search on attribute "actors" because it is an array.', $documents['body']['message']);
    }

    public function testUpdateDocument(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Thor: Ragnaroc',
                'releaseYear' => 2017,
                'birthDay' => '1976-06-12 14:12:55',
                'actors' => [],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $id = $document['body']['$id'];

        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertEquals($data['moviesId'], $document['body'][$this->getContainerIdResponseKey()]);
        $this->assertArrayNotHasKey('$collection', $document['body']);
        $this->assertEquals($databaseId, $document['body']['$databaseId']);
        $this->assertEquals($document['body']['title'], 'Thor: Ragnaroc');
        $this->assertEquals($document['body']['releaseYear'], 2017);
        $dateValidator = new DatetimeValidator();
        $this->assertEquals(true, $dateValidator->isValid($document['body']['$createdAt']));
        $this->assertEquals(true, $dateValidator->isValid($document['body']['birthDay']));
        $this->assertContains(Permission::read(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);
        $this->assertContains(Permission::update(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);
        $this->assertContains(Permission::delete(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);

        $document = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Thor: Ragnarok',
            ],
            'permissions' => [
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users()),
            ],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals($document['body']['$id'], $id);
        $this->assertEquals($data['moviesId'], $document['body'][$this->getContainerIdResponseKey()]);
        $this->assertArrayNotHasKey('$collection', $document['body']);
        $this->assertEquals($databaseId, $document['body']['$databaseId']);
        $this->assertEquals($document['body']['title'], 'Thor: Ragnarok');
        $this->assertEquals($document['body']['releaseYear'], 2017);
        $this->assertContains(Permission::read(Role::users()), $document['body']['$permissions']);
        $this->assertContains(Permission::update(Role::users()), $document['body']['$permissions']);
        $this->assertContains(Permission::delete(Role::users()), $document['body']['$permissions']);

        $document = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $id = $document['body']['$id'];

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals($data['moviesId'], $document['body'][$this->getContainerIdResponseKey()]);
        $this->assertArrayNotHasKey('$collection', $document['body']);
        $this->assertEquals($databaseId, $document['body']['$databaseId']);
        $this->assertEquals($document['body']['title'], 'Thor: Ragnarok');
        $this->assertEquals($document['body']['releaseYear'], 2017);

        $response = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-timestamp' => DateTime::formatTz(DateTime::now()),
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Thor: Ragnarok',
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Test readonly attributes are ignored
        $response = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-timestamp' => DateTime::formatTz(DateTime::now()),
        ], $this->getHeaders()), [
            'data' => [
                '$id' => 'newId',
                '$sequence' => 9999,
                $this->getContainerIdResponseKey() => 'newContainerId',
                '$databaseId' => 'newDatabaseId',
                '$createdAt' => '2024-01-01T00:00:00.000+00:00',
                '$updatedAt' => '2024-01-01T00:00:00.000+00:00',
                'title' => 'Thor: Ragnarok',
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($id, $response['body']['$id']);
        $this->assertEquals($data['moviesId'], $response['body'][$this->getContainerIdResponseKey()]);
        $this->assertEquals($databaseId, $response['body']['$databaseId']);

        if ($this->getSide() === 'client') {
            $this->assertNotEquals('2024-01-01T00:00:00.000+00:00', $response['body']['$createdAt']);
            $this->assertNotEquals('2024-01-01T00:00:00.000+00:00', $response['body']['$updatedAt']);
        } else {
            $this->assertEquals('2024-01-01T00:00:00.000+00:00', $response['body']['$createdAt']);
            $this->assertEquals('2024-01-01T00:00:00.000+00:00', $response['body']['$updatedAt']);
        }
    }

    public function testFractionalOperandsOnAnIntegerColumnRoundOnceForEveryEngine(): void
    {
        if (!$this->getSupportForOperators()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $keyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $userHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $keyHeaders, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Fractional operands',
            $this->getSecurityParam() => false,
            'permissions' => [
                Permission::create(Role::users()),
                Permission::read(Role::users()),
                Permission::update(Role::users()),
            ],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $attribute = $this->createAttribute($databaseId, $collectionId, 'integer', ['key' => 'count', 'required' => false]);
        $this->assertSame(202, $attribute['headers']['status-code']);
        $attribute = $this->createAttribute($databaseId, $collectionId, 'integer', ['key' => 'counts', 'required' => false, 'array' => true]);
        $this->assertSame(202, $attribute['headers']['status-code']);
        $this->waitForAllAttributes($databaseId, $collectionId);

        $record = fn (array $data): string => $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $userHeaders, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => $data,
        ])['body']['$id'];
        $read = fn (string $recordId): array => $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $recordId), $userHeaders)['body'];

        /**
         * Test for SUCCESS
         */
        // [stored, operator, expected]
        $rounded = [
            'increment rounds a half away from zero' => [11, Operator::increment(1.5), 13],
            'increment rounds a half away from zero on an even count' => [10, Operator::increment(1.5), 12],
            'increment of a half onto a negative count' => [-12, Operator::increment(0.5), -11],
            'negative increment rounds a half away from zero' => [10, Operator::increment(-2.5), 7],
            'decrement rounds a half away from zero' => [11, Operator::decrement(0.5), 10],
            'increment below a half changes nothing' => [10, Operator::increment(0.4), 10],
            'decrement below a half changes nothing' => [10, Operator::decrement(0.4), 10],
            'increment below a half ignores its limit' => [10, Operator::increment(0.4, 5), 10],
            'increment within a limit' => [11, Operator::increment(1.5, 20), 13],
            'decrement within a limit' => [11, Operator::decrement(0.5, 0), 10],
            'increment onto a floored limit' => [11, Operator::increment(1.5, 13.5), 13],
            'increment past a floored limit' => [12, Operator::increment(1.5, 13.9), 12],
            'decrement onto a ceiled limit' => [5, Operator::decrement(2, 2.1), 3],
            'decrement past a ceiled limit' => [4, Operator::decrement(1.5, 2.1), 4],
        ];
        foreach ($rounded as $name => [$stored, $operator, $expected]) {
            $recordId = $record(['count' => $stored]);
            $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $recordId), $userHeaders, [
                'data' => ['count' => $operator->toString()],
            ]);

            $this->assertSame(200, $updated['headers']['status-code'], "{$name}: " . ($updated['body']['message'] ?? ''));
            $this->assertSame($expected, $updated['body']['count'], $name);
            $this->assertSame($expected, $read($recordId)['count'], $name);
        }

        $recordId = $record(['count' => 11]);
        $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $collectionId, $recordId), $userHeaders, [
            'data' => ['count' => Operator::increment(1.5, 20)->toString()],
        ]);
        $this->assertSame(200, $upserted['headers']['status-code'], $upserted['body']['message'] ?? '');
        $this->assertSame(13, $read($recordId)['count'], 'An upsert rounds the amount as an update does');

        $even = $record(['count' => 10]);
        $odd = $record(['count' => 11]);
        $bulk = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId), $keyHeaders, [
            'data' => ['count' => Operator::increment(1.5, 100)->toString()],
            'queries' => [Query::equal('$id', [$even, $odd])->toString()],
        ]);
        $this->assertSame(200, $bulk['headers']['status-code'], $bulk['body']['message'] ?? '');
        $this->assertSame(2, $bulk['body']['total']);
        $this->assertSame(12, $read($even)['count'], 'A bulk update adds the rounded amount to every document');
        $this->assertSame(13, $read($odd)['count'], 'A bulk update adds the rounded amount to every document');

        $recordId = $record(['count' => 10]);
        $increased = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $recordId) . '/count/increment', $userHeaders, [
            'value' => 1.5,
        ]);
        $this->assertSame(200, $increased['headers']['status-code'], $increased['body']['message'] ?? '');
        $this->assertSame(12, $increased['body']['count']);
        $this->assertSame(12, $read($recordId)['count'], 'A counter rounds its change as the operator does');

        /**
         * Test for FAILURE
         */
        $refused = [
            'multiply by a fraction' => [5, Operator::multiply(2.5)],
            'multiply by a fraction within a limit' => [5, Operator::multiply(2.5, 100)],
            'multiply with a fractional limit' => [13, Operator::multiply(2, 25.5)],
            'divide by a fraction' => [10, Operator::divide(1.5)],
            'divide by a fraction with a limit' => [5, Operator::divide(0.4, 0)],
            'divide with a fractional limit' => [5, Operator::divide(2, 0.5)],
            'modulo by a fraction' => [13, Operator::modulo(3.5)],
            'power by a fraction' => [2, Operator::power(2.5)],
            'power with a fractional limit' => [3, Operator::power(2, 8.5)],
            'power by a negative fraction' => [4, Operator::power(-0.5)],
        ];
        foreach ($refused as $name => [$stored, $operator]) {
            $recordId = $record(['count' => $stored]);
            $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $recordId), $userHeaders, [
                'data' => ['count' => $operator->toString()],
            ]);

            $this->assertSame(400, $updated['headers']['status-code'], "{$name}: a fractional operand of this operator on an integer is refused");
            $this->assertSame($stored, $read($recordId)['count'], $name);
        }

        $recordId = $record(['counts' => [1]]);
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $recordId), $userHeaders, [
            'data' => ['counts' => Operator::arrayAppend([1.5, -2.5, 0.9999])->toString()],
        ]);
        $this->assertSame(400, $updated['headers']['status-code'], 'A fractional item added to an integer array is refused');
        $this->assertSame([1], $read($recordId)['counts']);
    }

    public function testOperators(): void
    {
        if (!$this->getSupportForOperators()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Test Database for Operators'
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        // Create collection
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Operator Tests',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        // Create attributes
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'title',
            'size' => 256,
            'required' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'releaseYear',
            'required' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'duration',
            'required' => false,
        ]);


        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'actors',
            'size' => 256,
            'required' => false,
            'array' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'integers',
            'required' => false,
            'array' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'tagline',
            'size' => 512,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/datetime', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'birthDay',
            'required' => false,
        ]);

        // Wait for attributes to be created
        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create a document to test operators
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Operator Test',
                'releaseYear' => 2020,
                'duration' => 120,
                'actors' => ['Actor1', 'Actor2'],
                'integers' => [10, 20],
                'tagline' => 'Original',
                'birthDay' => '2020-01-01 12:00:00',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];

        // Test increment operator on integer
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'releaseYear' => Operator::increment(5)->toString(),
                'duration' => Operator::increment(10)->toString(),
            ],
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals(2025, $updated['body']['releaseYear']);
        $this->assertEquals(130, $updated['body']['duration']);

        // Test decrement operator
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'releaseYear' => Operator::decrement(3)->toString(),
            ],
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals(2022, $updated['body']['releaseYear']);

        // Test array append operator
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'actors' => Operator::arrayAppend(['Actor3'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals(['Actor1', 'Actor2', 'Actor3'], $updated['body']['actors']);

        // Test array prepend operator
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'actors' => Operator::arrayPrepend(['Actor0'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals(['Actor0', 'Actor1', 'Actor2', 'Actor3'], $updated['body']['actors']);

        // Test string concat operator
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'tagline' => Operator::stringConcat(' Appended')->toString(),
            ],
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals('Original Appended', $updated['body']['tagline']);

        // Test multiple operators in a single update
        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'releaseYear' => Operator::increment(1)->toString(),
                'integers' => Operator::arrayAppend([30])->toString(),
            ],
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals(2023, $updated['body']['releaseYear']);
        $this->assertEquals([10, 20, 30], $updated['body']['integers']);

        // Test upsert with operators
        $upsertId = Id::unique();
        $upserted = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $upsertId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Upsert Test',
                'releaseYear' => 2020,
                'actors' => [],
                'birthDay' => '2020-01-01 12:00:00',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(200, $upserted['headers']['status-code']);

        $upserted = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $upsertId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Upsert Test Updated',
                'releaseYear' => Operator::increment(5)->toString(),
                'actors' => [],
                'birthDay' => '2020-01-01 12:00:00',
            ],
        ]);

        $this->assertEquals(200, $upserted['headers']['status-code']);
        $this->assertEquals(2025, $upserted['body']['releaseYear']);
    }

    public function testBulkWritesRequireKeyOrPrivilegedUser(): void
    {
        $databaseId = $this->setupDatabase()['databaseId'];
        $keyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $callerHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $schema = $this->getSupportForAttributes()
            ? [$this->getSchemaResource() => [['key' => 'title', 'type' => ColumnType::String->value, 'size' => 64]]]
            : [];

        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $keyHeaders, array_merge([
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Bulk Writes',
            'permissions' => [
                Permission::create(Role::users()),
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users()),
            ],
            $this->getSecurityParam() => false,
        ], $schema));

        $this->assertSame(201, $container['headers']['status-code'], $container['body']['message'] ?? '');
        $containerId = $container['body']['$id'];

        $record = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $keyHeaders, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'Original'],
        ]);

        $this->assertSame(201, $record['headers']['status-code'], $record['body']['message'] ?? '');
        $recordId = $record['body']['$id'];

        $writes = [
            'bulk create' => [201, fn (): array => $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $callerHeaders, [
                $this->getRecordResource() => [
                    ['$id' => Id::unique(), 'title' => 'Created'],
                ],
            ])],
            'bulk update' => [200, fn (): array => $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $containerId), $callerHeaders, [
                'data' => [
                    'title' => 'Updated',
                    '$permissions' => [Permission::read(Role::any())],
                ],
            ])],
            'bulk upsert' => [200, fn (): array => $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $containerId), $callerHeaders, [
                $this->getRecordResource() => [
                    ['$id' => $recordId, 'title' => 'Upserted', '$createdAt' => '2000-01-01T00:00:00.000+00:00'],
                ],
            ])],
            'bulk delete' => [200, fn (): array => $this->client->call(Client::METHOD_DELETE, $this->getRecordUrl($databaseId, $containerId), $callerHeaders, [
                'queries' => [Query::equal('$id', [$recordId])->toString()],
            ])],
        ];

        if ($this->getSide() !== 'client') {
            /**
             * Test for SUCCESS
             */
            foreach ($writes as $write => [$status, $call]) {
                $response = $call();
                $this->assertSame($status, $response['headers']['status-code'], $write . ': ' . ($response['body']['message'] ?? ''));
            }

            return;
        }

        /**
         * Test for FAILURE
         */
        foreach ($writes as $write => [, $call]) {
            $response = $call();
            $this->assertSame(401, $response['headers']['status-code'], $write . ' must refuse a session');
            $this->assertSame(Exception::GENERAL_UNAUTHORIZED_SCOPE, $response['body']['type'], $write);
        }

        $unchanged = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId, $recordId), $keyHeaders);

        $this->assertSame(200, $unchanged['headers']['status-code'], 'A refused bulk delete leaves the record in place');
        $this->assertSame('Original', $unchanged['body']['title']);
        $this->assertSame([], $unchanged['body']['$permissions'], 'A refused bulk update grants no permissions');
        $this->assertSame($record['body']['$createdAt'], $unchanged['body']['$createdAt'], 'A refused bulk upsert keeps the original timestamp');

        $listed = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $containerId), $keyHeaders);

        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertSame(1, $listed['body']['total'], 'A refused bulk create adds no records');
    }

    public function testBulkOperators(): void
    {
        if (!$this->getSupportForOperators()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Test Database for Bulk Operators'
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        // Create collection
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Bulk Operator Tests',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::users()),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        // Create attributes
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'title',
            'size' => 256,
            'required' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'releaseYear',
            'required' => true,
        ]);


        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'actors',
            'size' => 256,
            'required' => false,
            'array' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/datetime', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'birthDay',
            'required' => false,
        ]);

        // Wait for attributes to be created
        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create multiple documents
        $document1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Bulk Test 1',
                'releaseYear' => 2020,
                'actors' => ['Actor1'],
                'birthDay' => '2020-01-01 12:00:00',
            ],
            'permissions' => [
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users()),
            ],
        ]);

        $document2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Bulk Test 2',
                'releaseYear' => 2021,
                'actors' => ['Actor2'],
                'birthDay' => '2020-01-01 12:00:00',
            ],
            'permissions' => [
                Permission::read(Role::users()),
                Permission::update(Role::users()),
                Permission::delete(Role::users()),
            ],
        ]);

        $this->assertEquals(201, $document1['headers']['status-code']);
        $this->assertEquals(201, $document2['headers']['status-code']);

        // Test bulk update with operators
        $bulkUpdate = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'releaseYear' => Operator::increment(10)->toString(),
            ],
            'queries' => [
                Query::startsWith('title', 'Bulk Test')->toString(),
            ],
        ]);

        $this->assertEquals(200, $bulkUpdate['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, $bulkUpdate['body']['total']);

        // Verify the updates
        $verify1 = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document1['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $verify1['headers']['status-code']);
        $this->assertEquals(2030, $verify1['body']['releaseYear']);

        $verify2 = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document2['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $verify2['headers']['status-code']);
        $this->assertEquals(2031, $verify2['body']['releaseYear']);
    }

    public function testEncryptedAttributeOperators(): void
    {
        if (!$this->getSupportForOperators()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Encrypted operators',
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $secret = $this->createAttribute($databaseId, $collectionId, 'varchar', [
            'key' => 'secret',
            'required' => false,
            'size' => 200,
            'encrypt' => true,
        ]);
        $this->assertEquals(202, $secret['headers']['status-code']);
        $this->waitForAttribute($databaseId, $collectionId, 'secret');

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['secret' => 'banana'],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];

        /**
         * Test for FAILURE
         */
        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers, [
            'data' => ['secret' => Operator::stringReplace('a', 'o')->toString()],
        ]);
        $this->assertEquals(400, $document['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), $headers, [
            'data' => ['secret' => 'cherry'],
        ]);
        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertSame('cherry', $document['body']['secret']);
    }

    public function testDeleteDocument(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Thor: Ragnarok',
                'releaseYear' => 2017,
                'birthDay' => '1975-06-12 14:12:55',
                'actors' => [],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $id = $document['body']['$id'];

        $this->assertEquals(201, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $document['headers']['status-code']);
    }

    public function testInvalidDocumentStructure(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), array_merge([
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
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'invalidDocumentStructure',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $this->assertEquals('invalidDocumentStructure', $collection['body']['name']);

        $collectionId = $collection['body']['$id'];

        $email = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'email',
            'required' => false,
        ]);

        $enum = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/enum', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'enum',
            'elements' => ['yes', 'no', 'maybe'],
            'required' => false,
        ]);

        $ip = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/ip', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'ip',
            'required' => false,
        ]);

        $url = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/url', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'url',
            'size' => 256,
            'required' => false,
        ]);

        $range = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'range',
            'required' => false,
            'min' => 1,
            'max' => 10,
        ]);

        // TODO@kodumbeats min and max are rounded in error message
        $floatRange = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/float', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'floatRange',
            'required' => false,
            'min' => 1.1,
            'max' => 1.4,
        ]);

        $probability = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/float', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'probability',
            'required' => false,
            'default' => 0,
            'min' => 0,
            'max' => 1,
        ]);

        $upperBound = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'upperBound',
            'required' => false,
            'max' => 10,
        ]);

        $lowerBound = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'lowerBound',
            'required' => false,
            'min' => 5,
        ]);

        /**
         * Test for failure
         */

        $invalidRange = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
            'content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'invalidRange',
            'required' => false,
            'min' => 4,
            'max' => 3,
        ]);

        $defaultArray = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
            'content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'defaultArray',
            'required' => false,
            'default' => 42,
            'array' => true,
        ]);

        $defaultRequired = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'attributeId' => Id::custom('defaultRequired'),
            'required' => true,
            'default' => 12
        ]);

        $enumDefault = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/enum', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'attributeId' => Id::custom('enumDefault'),
            'elements' => ['north', 'west'],
            'default' => 'south'
        ]);

        $enumDefaultStrict = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/enum', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'attributeId' => Id::custom('enumDefault'),
            'elements' => ['north', 'west'],
            'default' => 'NORTH'
        ]);

        $goodDatetime = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/datetime', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'birthDay',
            'required' => false,
            'default' => null
        ]);

        $datetimeDefault = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/datetime', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'badBirthDay',
            'required' => false,
            'default' => 'bad'
        ]);

        $this->assertEquals(202, $email['headers']['status-code']);
        $this->assertEquals(202, $ip['headers']['status-code']);
        $this->assertEquals(202, $url['headers']['status-code']);
        $this->assertEquals(202, $range['headers']['status-code']);
        $this->assertEquals(202, $floatRange['headers']['status-code'], 'Float range creation failed: ' . \json_encode($floatRange['body'] ?? []));
        $this->assertEquals(202, $probability['headers']['status-code']);
        $this->assertEquals(202, $upperBound['headers']['status-code']);
        $this->assertEquals(202, $lowerBound['headers']['status-code']);
        $this->assertEquals(202, $enum['headers']['status-code']);
        $this->assertEquals(202, $goodDatetime['headers']['status-code']);
        $this->assertEquals(400, $invalidRange['headers']['status-code']);
        $this->assertEquals(400, $defaultArray['headers']['status-code']);
        $this->assertEquals(400, $defaultRequired['headers']['status-code']);
        $this->assertEquals(400, $enumDefault['headers']['status-code']);
        $this->assertEquals(400, $enumDefaultStrict['headers']['status-code']);
        $this->assertEquals('Minimum value must be lesser than maximum value', $invalidRange['body']['message']);
        $this->assertEquals('Cannot set default value for array ' . $this->getSchemaResource(), $defaultArray['body']['message']);
        $this->assertEquals(400, $datetimeDefault['headers']['status-code']);
        // wait for worker to add attributes
        $this->waitForAllAttributes($databaseId, $collectionId);

        $collection = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), []);

        $this->assertCount(10, $collection['body'][$this->getSchemaResource()]);

        /**
         * Test for successful validation
         */

        $goodEmail = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'email' => 'user@example.com',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $goodEnum = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'enum' => 'yes',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $goodIp = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'ip' => '1.1.1.1',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $goodUrl = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'url' => 'http://www.example.com',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $goodRange = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'range' => 3,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $goodFloatRange = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'floatRange' => 1.4,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $goodProbability = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'probability' => 0.99999,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $notTooHigh = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'upperBound' => 8,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $notTooLow = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'lowerBound' => 8,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $this->assertEquals(201, $goodEmail['headers']['status-code']);
        $this->assertEquals(201, $goodEnum['headers']['status-code']);
        $this->assertEquals(201, $goodIp['headers']['status-code']);
        $this->assertEquals(201, $goodUrl['headers']['status-code']);
        $this->assertEquals(201, $goodRange['headers']['status-code']);
        $this->assertEquals(201, $goodFloatRange['headers']['status-code']);
        $this->assertEquals(201, $goodProbability['headers']['status-code']);
        $this->assertEquals(201, $notTooHigh['headers']['status-code']);
        $this->assertEquals(201, $notTooLow['headers']['status-code']);

        /*
         * Test that custom validators reject documents
         */

        $badEmail = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'email' => 'user@@example.com',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $badEnum = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'enum' => 'badEnum',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $badIp = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'ip' => '1.1.1.1.1',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $badUrl = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'url' => 'example...com',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $badRange = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'range' => 11,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $badFloatRange = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'floatRange' => 2.5,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $badProbability = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'probability' => 1.1,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $tooHigh = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'upperBound' => 11,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $tooLow = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'lowerBound' => 3,
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $badTime = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'unique()',
            'data' => [
                'birthDay' => '2020-10-10 27:30:10+01:00',
            ],
            'read' => ['user:' . $this->getUser()['$id']],
            'write' => ['user:' . $this->getUser()['$id']],
        ]);

        $this->assertEquals(400, $badEmail['headers']['status-code']);
        $this->assertEquals(400, $badEnum['headers']['status-code']);
        $this->assertEquals(400, $badIp['headers']['status-code']);
        $this->assertEquals(400, $badUrl['headers']['status-code']);
        $this->assertEquals(400, $badRange['headers']['status-code']);
        $this->assertEquals(400, $badFloatRange['headers']['status-code']);
        $this->assertEquals(400, $badProbability['headers']['status-code']);
        $this->assertEquals(400, $tooHigh['headers']['status-code']);
        $this->assertEquals(400, $tooLow['headers']['status-code']);
        $this->assertEquals(400, $badTime['headers']['status-code']);
        $this->assertEquals('Invalid document structure: Attribute "email" has invalid format. Value must be a valid email address', $badEmail['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "enum" has invalid format. Value must be one of (yes, no, maybe)', $badEnum['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "ip" has invalid format. Value must be a valid IP address', $badIp['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "url" has invalid format. Value must be a valid URL', $badUrl['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "range" has invalid format. Value must be a valid range between 1 and 10', $badRange['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "floatRange" has invalid format. Value must be a valid range between 1 and 1', $badFloatRange['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "probability" has invalid format. Value must be a valid range between 0 and 1', $badProbability['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "upperBound" has invalid format. Value must be a valid range between -9,223,372,036,854,775,808 and 10', $tooHigh['body']['message']);
        $this->assertEquals('Invalid document structure: Attribute "lowerBound" has invalid format. Value must be a valid range between 5 and 9,223,372,036,854,775,807', $tooLow['body']['message']);
    }

    public function testDefaultPermissions(): void
    {
        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Captain America',
                'releaseYear' => 1944,
                'actors' => [],
            ],
        ]);

        $id = $document['body']['$id'];

        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertEquals($document['body']['title'], 'Captain America');
        $this->assertEquals($document['body']['releaseYear'], 1944);
        $this->assertIsArray($document['body']['$permissions']);

        if ($this->getSide() == 'client') {
            $this->assertCount(3, $document['body']['$permissions']);
            $this->assertContains(Permission::read(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);
            $this->assertContains(Permission::update(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);
            $this->assertContains(Permission::delete(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);
        }

        if ($this->getSide() == 'server') {
            $this->assertCount(0, $document['body']['$permissions']);
            $this->assertEquals([], $document['body']['$permissions']);
        }

        // Updated Permissions

        $document = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Captain America 2',
                'releaseYear' => 1945,
                'actors' => [],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id']))
            ],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals($document['body']['title'], 'Captain America 2');
        $this->assertEquals($document['body']['releaseYear'], 1945);

        // This differs from the old permissions model because we don't inherit
        // existing document permissions on update, unless none were supplied,
        // so that specific types can be removed if wanted.
        $this->assertCount(2, $document['body']['$permissions']);
        $this->assertEquals([
            Permission::read(Role::user($this->getUser()['$id'])),
            Permission::update(Role::user($this->getUser()['$id'])),
        ], $document['body']['$permissions']);

        $document = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals($document['body']['title'], 'Captain America 2');
        $this->assertEquals($document['body']['releaseYear'], 1945);

        $this->assertCount(2, $document['body']['$permissions']);
        $this->assertEquals([
            Permission::read(Role::user($this->getUser()['$id'])),
            Permission::update(Role::user($this->getUser()['$id'])),
        ], $document['body']['$permissions']);

        // Reset Permissions

        $document = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'title' => 'Captain America 3',
                'releaseYear' => 1946,
                'actors' => [],
            ],
            'permissions' => [],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals($document['body']['title'], 'Captain America 3');
        $this->assertEquals($document['body']['releaseYear'], 1946);
        $this->assertCount(0, $document['body']['$permissions']);
        $this->assertEquals([], $document['body']['$permissions']);

        // Check client side can no longer read the document.
        $document = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $data['moviesId']) . '/' . $this->getRecordResource() . '/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        switch ($this->getSide()) {
            case 'client':
                $this->assertEquals(404, $document['headers']['status-code']);
                break;
            case 'server':
                $this->assertEquals(200, $document['headers']['status-code']);
                break;
        }
    }

    public function testEnforceCollectionAndDocumentPermissions(): void
    {
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'EnforceCollectionAndDocumentPermissions',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('EnforceCollectionAndDocumentPermissions', $database['body']['name']);

        $databaseId = $database['body']['$id'];
        $user = $this->getUser()['$id'];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'enforceCollectionAndDocumentPermissions',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::read(Role::user($user)),
                Permission::create(Role::user($user)),
                Permission::update(Role::user($user)),
                Permission::delete(Role::user($user)),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $this->assertEquals($collection['body']['name'], 'enforceCollectionAndDocumentPermissions');
        $this->assertEquals($collection['body'][$this->getSecurityResponseKey()], true);

        $collectionId = $collection['body']['$id'];
        if ($this->getSupportForAttributes()) {
            $attribute = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => 'attribute',
                'size' => 64,
                'required' => true,
            ]);
            $this->assertEquals(202, $attribute['headers']['status-code'], 202);
            $this->assertEquals('attribute', $attribute['body']['key']);

            // wait for db to add attribute
            $this->waitForAttribute($databaseId, $collectionId, 'attribute');
        }

        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'key_attribute',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['attribute'],
        ]);

        $this->assertEquals(202, $index['headers']['status-code']);
        $this->assertEquals('key_attribute', $index['body']['key']);

        // wait for db to add index
        $this->waitForIndex($databaseId, $collectionId, 'key_attribute');

        $document1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'attribute' => 'one',
            ],
            'permissions' => [
                Permission::read(Role::user($user)),
                Permission::update(Role::user($user)),
                Permission::delete(Role::user($user)),
            ]
        ]);

        $this->assertEquals(201, $document1['headers']['status-code']);

        $document2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'attribute' => 'one',
            ],
            'permissions' => [
                Permission::update(Role::user($user)),
                Permission::delete(Role::user($user)),
            ]
        ]);

        $this->assertEquals(201, $document2['headers']['status-code']);

        $document3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'attribute' => 'one',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom('other'))),
                Permission::update(Role::user(Id::custom('other'))),
            ],
        ]);

        $this->assertEquals(201, $document3['headers']['status-code']);

        $documentsUser1 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        // Current user has read permission on the collection so can get any document
        $this->assertEquals(3, $documentsUser1['body']['total']);
        $this->assertCount(3, $documentsUser1['body'][$this->getRecordResource()]);

        $document3GetWithCollectionRead = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document3['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        // Current user has read permission on the collection so can get any document
        $this->assertEquals(200, $document3GetWithCollectionRead['headers']['status-code']);

        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';
        $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => Id::custom('other'),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);
        $session2 = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $session2 = $session2['cookies']['a_session_' . $this->getProject()['$id']];

        $document3GetWithDocumentRead = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document3['body']['$id'], [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session2,
        ]);

        // Current user has no collection permissions but has read permission for this document
        $this->assertEquals(200, $document3GetWithDocumentRead['headers']['status-code']);

        $document2GetFailure = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document2['body']['$id'], [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session2,
        ]);

        // Current user has no collection or document permissions for this document
        $this->assertEquals(404, $document2GetFailure['headers']['status-code']);

        $documentsUser2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session2,
        ]);

        // Current user has no collection permissions but has read permission for one document
        $this->assertEquals(1, $documentsUser2['body']['total']);
        $this->assertCount(1, $documentsUser2['body'][$this->getRecordResource()]);
    }

    public function testEnforceCollectionPermissions(): void
    {
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'EnforceCollectionPermissions',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('EnforceCollectionPermissions', $database['body']['name']);

        $databaseId = $database['body']['$id'];
        $user = $this->getUser()['$id'];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'enforceCollectionPermissions',
            'permissions' => [
                Permission::read(Role::user($user)),
                Permission::create(Role::user($user)),
                Permission::update(Role::user($user)),
                Permission::delete(Role::user($user)),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $this->assertEquals($collection['body']['name'], 'enforceCollectionPermissions');
        $this->assertEquals($collection['body'][$this->getSecurityResponseKey()], false);

        $collectionId = $collection['body']['$id'];
        if ($this->getSupportForAttributes()) {
            $attribute = $this->createAttribute($databaseId, $collectionId, 'string', [
                'key' => 'attribute',
                'size' => 64,
                'required' => true,
            ]);
            $this->assertEquals(202, $attribute['headers']['status-code'], 202);
            $this->assertEquals('attribute', $attribute['body']['key']);

            $this->waitForAttribute($databaseId, $collectionId, 'attribute');
        }

        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'key_attribute',
            'type' => 'key',
            $this->getIndexAttributesParam() => ['attribute'],
        ]);

        $this->assertEquals(202, $index['headers']['status-code'], 'Index creation failed: ' . json_encode($index['body'] ?? []));
        $this->assertEquals('key_attribute', $index['body']['key']);

        $this->waitForIndex($databaseId, $collectionId, 'key_attribute');

        $document1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'attribute' => 'one',
            ],
            'permissions' => [
                Permission::read(Role::user($user)),
                Permission::update(Role::user($user)),
                Permission::delete(Role::user($user)),
            ]
        ]);

        $this->assertEquals(201, $document1['headers']['status-code']);

        $document2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'attribute' => 'one',
            ],
            'permissions' => [
                Permission::update(Role::user($user)),
                Permission::delete(Role::user($user)),
            ]
        ]);

        $this->assertEquals(201, $document2['headers']['status-code']);

        $document3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'attribute' => 'one',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom('other2'))),
                Permission::update(Role::user(Id::custom('other2'))),
            ],
        ]);

        $this->assertEquals(201, $document3['headers']['status-code']);

        $documentsUser1 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        // Current user has read permission on the collection so can get any document
        $this->assertEquals(3, $documentsUser1['body']['total']);
        $this->assertCount(3, $documentsUser1['body'][$this->getRecordResource()]);

        $document3GetWithCollectionRead = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document3['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        // Current user has read permission on the collection so can get any document
        $this->assertEquals(200, $document3GetWithCollectionRead['headers']['status-code']);

        $email = uniqid() . 'user2@localhost.test';
        $password = 'password';
        $name = 'User Name';
        $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => Id::custom('other2'),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);
        $session2 = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $session2 = $session2['cookies']['a_session_' . $this->getProject()['$id']];

        $document3GetWithDocumentRead = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document3['body']['$id'], [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session2,
        ]);

        // other2 has no collection permissions and document permissions are disabled
        // $this->assertEquals(404, $document3GetWithDocumentRead['headers']['status-code']);

        $documentsUser2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session2,
        ]);

        // other2 has no collection permissions and document permissions are disabled
        $this->assertEquals(401, $documentsUser2['headers']['status-code']);

        // Enable document permissions
        $collection = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'name' => $collection['body']['name'],
            $this->getSecurityParam() => true,
        ]);

        $documentsUser2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session2,
        ]);

        // Current user has no collection permissions read access to one document
        $this->assertEquals(1, $documentsUser2['body']['total']);
        $this->assertCount(1, $documentsUser2['body'][$this->getRecordResource()]);
    }

    public function testUniqueIndexDuplicate(): void
    {
        // Use a dedicated collection for this test to avoid interference from other tests
        // that may add duplicate titles to the shared movies collection in the same process
        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Create a dedicated collection for unique index testing
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $serverHeaders, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'uniqueIndexTest',
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            $this->getSecurityParam() => true,
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        // Add a title attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', $serverHeaders, [
            'key' => 'title',
            'size' => 256,
            'required' => true,
        ]);
        $this->waitForAttribute($databaseId, $collectionId, 'title');

        // Add two documents with unique titles
        $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'Unique Title A'],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);
        $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['title' => 'Unique Title B'],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        // Create unique index on title
        $uniqueIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), $serverHeaders, [
            'key' => 'unique_title',
            'type' => 'unique',
            $this->getIndexAttributesParam() => ['title'],
            'orders' => ['DESC'],
        ]);

        $this->assertEquals(202, $uniqueIndex['headers']['status-code']);

        $this->waitForIndex($databaseId, $collectionId, 'unique_title');

        // test for failure - inserting duplicate title
        $duplicate = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Unique Title A',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertEquals($this->getUniqueConstraintException(), $duplicate['body']['type']);
        $this->assertStringNotContainsString('requested ID', $duplicate['body']['message']);

        // Test for exception when inserting new doc and then updating to conflict
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Unique Title C',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $this->assertEquals(201, $document['headers']['status-code']);

        // Test for exception when updating document to conflict
        $duplicate = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . $document['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Unique Title A',
            ],
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertEquals($this->getUniqueConstraintException(), $duplicate['body']['type']);
        $this->assertStringNotContainsString('requested ID', $duplicate['body']['message']);

    }

    private function getUniqueConstraintException(): string
    {
        return $this->getRecordResource() === 'rows'
            ? Exception::ROW_UNIQUE_CONSTRAINT_VIOLATION
            : Exception::DOCUMENT_UNIQUE_CONSTRAINT_VIOLATION;
    }

    public function testPersistentCreatedAt(): void
    {
        $data = $this->setupDocuments();
        $headers = $this->getSide() === 'client' ? array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()) : [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ];

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($data['databaseId'], $data['moviesId']), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Creation Date Test',
                'releaseYear' => 2000
            ]
        ]);

        $this->assertEquals($document['body']['title'], 'Creation Date Test');

        $documentId = $document['body']['$id'];
        $createdAt = $document['body']['$createdAt'];
        $updatedAt = $document['body']['$updatedAt'];

        \usleep(500000);

        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($data['databaseId'], $data['moviesId'], $documentId), $headers, [
            'data' => [
                'title' => 'Updated Date Test',
            ]
        ]);

        $updatedAtSecond = $document['body']['$updatedAt'];

        $this->assertEquals($document['body']['title'], 'Updated Date Test');
        $this->assertEquals($document['body']['$createdAt'], $createdAt);
        $this->assertNotEquals($document['body']['$updatedAt'], $updatedAt);

        \usleep(500000);

        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($data['databaseId'], $data['moviesId'], $documentId), $headers, [
            'data' => [
                'title' => 'Again Updated Date Test',
                '$createdAt' => '2022-08-01 13:09:23.040',
                '$updatedAt' => '2022-08-01 13:09:23.050'
            ]
        ]);
        if ($this->getSide() === 'client') {
            $this->assertEquals($document['body']['title'], 'Again Updated Date Test');
            $this->assertNotEquals($document['body']['$createdAt'], DateTime::formatTz('2022-08-01 13:09:23.040'));
            $this->assertNotEquals($document['body']['$updatedAt'], DateTime::formatTz('2022-08-01 13:09:23.050'));
        } else {
            $this->assertEquals($document['body']['title'], 'Again Updated Date Test');
            $this->assertEquals($document['body']['$createdAt'], DateTime::formatTz('2022-08-01 13:09:23.040'));
            $this->assertEquals($document['body']['$updatedAt'], DateTime::formatTz('2022-08-01 13:09:23.050'));

        }
    }

    public function testUpdatePermissionsWithEmptyPayload(): void
    {
        // Create Database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Empty Permissions',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);

        $databaseId = $database['body']['$id'];

        // Create collection
        $movies = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Movies',
            'permissions' => [
                Permission::create(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $movies['headers']['status-code']);
        $this->assertEquals($movies['body']['name'], 'Movies');

        $moviesId = $movies['body']['$id'];

        // create attribute
        if ($this->getSupportForAttributes()) {
            $title = $this->createAttribute($databaseId, $moviesId, 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]);

            $this->assertEquals(202, $title['headers']['status-code']);

            // wait for database worker to create attributes
            $this->waitForAttribute($databaseId, $moviesId, 'title');
        }
        // add document
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $moviesId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Captain America',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $id = $document['body']['$id'];

        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertCount(3, $document['body']['$permissions']);
        $this->assertContains(Permission::read(Role::any()), $document['body']['$permissions']);
        $this->assertContains(Permission::update(Role::any()), $document['body']['$permissions']);
        $this->assertContains(Permission::delete(Role::any()), $document['body']['$permissions']);

        // Send only read permission
        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $moviesId, $id), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'permissions' => [
                Permission::read(Role::user(Id::custom($this->getUser()['$id']))),
            ]
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertCount(1, $document['body']['$permissions']);

        // Send only mutation permissions
        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $moviesId, $id), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'permissions' => [
                Permission::update(Role::user(Id::custom($this->getUser()['$id']))),
                Permission::delete(Role::user(Id::custom($this->getUser()['$id']))),
            ],
        ]);

        if ($this->getSide() == 'server') {
            $this->assertEquals(200, $document['headers']['status-code']);
            $this->assertCount(2, $document['body']['$permissions']);
            $this->assertContains(Permission::update(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);
            $this->assertContains(Permission::delete(Role::user($this->getUser()['$id'])), $document['body']['$permissions']);
        }

        // remove collection
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $moviesId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
    }

    public function testAttributeBooleanDefault(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        /**
         * Test for SUCCESS
         */
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Boolean'
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);

        $collectionId = $collection['body']['$id'];

        $true = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/boolean', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'true',
            'required' => false,
            'default' => true
        ]);

        $this->assertEquals(202, $true['headers']['status-code']);

        $false = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/boolean', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'false',
            'required' => false,
            'default' => false
        ]);

        $this->assertEquals(202, $false['headers']['status-code']);
    }

    public function testOneToOneRelationship(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        $person = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'person',
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $person['headers']['status-code']);

        $library = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'library',
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            $this->getSecurityParam() => true,
        ]);

        $this->assertEquals(201, $library['headers']['status-code']);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $person['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'fullName',
            'size' => 255,
            'required' => false,
        ]);

        $this->waitForAttribute($databaseId, $person['body']['$id'], 'fullName');

        $relation = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $person['body']['$id']) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $library['body']['$id'],
            'type' => RelationshipType::OneToOne->value,
            'key' => 'library',
            'twoWay' => true,
            'twoWayKey' => 'person',
            'onDelete' => RelationshipDeleteAction::Cascade->value,
        ]);

        $this->waitForAttribute($databaseId, $person['body']['$id'], 'library');

        $libraryName = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $library['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'libraryName',
            'size' => 255,
            'required' => true,
        ]);

        $this->waitForAttribute($databaseId, $library['body']['$id'], 'libraryName');

        $this->assertEquals(202, $libraryName['headers']['status-code']);
        $this->assertEquals(202, $relation['headers']['status-code']);
        $this->assertEquals('library', $relation['body']['key']);
        $this->assertEquals('relationship', $relation['body']['type']);
        $this->assertEquals('processing', $relation['body']['status']);

        $attributes = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $person['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $attributes['headers']['status-code']);
        $this->assertEquals(2, $attributes['body']['total']);
        $attributes = $attributes['body'][$this->getSchemaResource()];
        $this->assertEquals($library['body']['$id'], $attributes[1][$this->getRelatedResourceKey()]);
        $this->assertEquals('oneToOne', $attributes[1]['relationType']);
        $this->assertEquals(true, $attributes[1]['twoWay']);
        $this->assertEquals('person', $attributes[1]['twoWayKey']);
        $this->assertEquals(RelationshipDeleteAction::Cascade->value, $attributes[1]['onDelete']);

        $attribute = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $person['body']['$id'], '', 'library'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals('available', $attribute['body']['status']);
        $this->assertEquals('library', $attribute['body']['key']);
        $this->assertEquals('relationship', $attribute['body']['type']);
        $this->assertEquals(false, $attribute['body']['required']);
        $this->assertEquals(false, $attribute['body']['array']);
        $this->assertEquals('oneToOne', $attribute['body']['relationType']);
        $this->assertEquals(true, $attribute['body']['twoWay']);
        $this->assertEquals('person', $attribute['body']['twoWayKey']);
        $this->assertEquals(RelationshipDeleteAction::Cascade->value, $attribute['body']['onDelete']);

        $person1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'library' => [
                    '$id' => 'library1',
                    '$permissions' => [
                        Permission::read(Role::any()),
                    ],
                    'libraryName' => 'Library 1',
                ],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals('Library 1', $person1['body']['library']['libraryName']);

        // Create without nested ID
        $person2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'library' => [
                    'libraryName' => 'Library 2',
                ],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals('Library 2', $person2['body']['library']['libraryName']);

        // Ensure IDs were set and internal IDs removed
        $this->assertEquals($databaseId, $person1['body']['$databaseId']);
        $this->assertEquals($databaseId, $person1['body']['library']['$databaseId']);

        $this->assertEquals($person['body']['$id'], $person1['body'][$this->getContainerIdResponseKey()]);
        $this->assertEquals($library['body']['$id'], $person1['body']['library'][$this->getContainerIdResponseKey()]);

        $this->assertArrayNotHasKey('$collection', $person1['body']);
        $this->assertArrayNotHasKey('$collection', $person1['body']['library']);
        $this->assertArrayHasKey('$sequence', $person1['body']);
        $this->assertArrayHasKey('$sequence', $person1['body']['library']);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['fullName', 'library.*'])->toString(),
                Query::equal('library', ['library1'])->toString(),
            ],
        ]);

        $this->assertEquals(1, $documents['body']['total']);
        $this->assertEquals('Library 1', $documents['body'][$this->getRecordResource()][0]['library']['libraryName']);
        $this->assertArrayHasKey('fullName', $documents['body'][$this->getRecordResource()][0]);

        $documents = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $person['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['library.*'])->toString(),
                Query::equal('library.libraryName', ['Library 1'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertEquals(1, $documents['body']['total']);
        $this->assertCount(1, $documents['body'][$this->getRecordResource()]);
        $this->assertEquals('Library 1', $documents['body'][$this->getRecordResource()][0]['library']['libraryName']);
        $this->assertEquals($person1['body']['$id'], $documents['body'][$this->getRecordResource()][0]['$id']);

        $response = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $person['body']['$id'], '', 'library'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $person) {
            $attribute = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $person['body']['$id'], '', 'library'), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]));
            $this->assertEquals(404, $attribute['headers']['status-code']);
            return true;
        }, 60000, 500);

        $attribute = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $person['body']['$id'], '', 'library'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(404, $attribute['headers']['status-code']);

        $person1 = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $person['body']['$id']) . '/' . $this->getRecordResource() . '/' . $person1['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertArrayNotHasKey('library', $person1['body']);

        //Test Deletion of related twoKey
        $attributes = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $library['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $attributes['headers']['status-code']);
        $this->assertEquals(1, $attributes['body']['total']);
        $this->assertEquals('libraryName', $attributes['body'][$this->getSchemaResource()][0]['key']);
    }

    public function testCreateRelatedPermissions(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $keyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $containerPermissions = [
            Permission::read(Role::users()),
            Permission::create(Role::users()),
            Permission::update(Role::users()),
        ];

        $parent = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $keyHeaders, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'parent',
            'permissions' => $containerPermissions,
            $this->getSecurityParam() => true,
        ]);
        $this->assertEquals(201, $parent['headers']['status-code']);
        $parentId = $parent['body']['$id'];

        $child = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $keyHeaders, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'child',
            'permissions' => $containerPermissions,
            $this->getSecurityParam() => true,
        ]);
        $this->assertEquals(201, $child['headers']['status-code']);
        $childId = $child['body']['$id'];

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $childId, 'string'), $keyHeaders, [
            'key' => 'name',
            'size' => 255,
            'required' => false,
        ]);
        $this->waitForAttribute($databaseId, $childId, 'name');

        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $parentId, 'relationship'), $keyHeaders, [
            $this->getRelatedIdParam() => $childId,
            'type' => RelationshipType::OneToOne->value,
            'key' => 'child',
        ]);
        $this->assertEquals(202, $relationship['headers']['status-code']);
        $this->waitForAttribute($databaseId, $parentId, 'child');

        $ownPermissions = [Permission::read(Role::user($this->getUser()['$id']))];
        $foreignPermissions = [
            Permission::read(Role::team('relatedPermissionsTeam')),
            Permission::write(Role::user('relatedPermissionsUser')),
        ];
        $expected = $this->getSide() === 'client' ? 401 : 201;

        /**
         * Test for SUCCESS
         */
        $documentId = Id::unique();
        $relatedId = Id::unique();
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $parentId), $headers, [
            $this->getRecordIdParam() => $documentId,
            'data' => [
                'child' => [
                    '$id' => $relatedId,
                    '$permissions' => $ownPermissions,
                    'name' => 'Own child',
                ],
            ],
        ]);

        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertEquals($ownPermissions, $document['body']['child']['$permissions']);

        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $parentId, $documentId), $headers, [
            'data' => [
                'child' => [
                    '$id' => $relatedId,
                    '$permissions' => $ownPermissions,
                    'name' => 'Renamed child',
                ],
            ],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);
        $this->assertEquals('Renamed child', $document['body']['child']['name']);

        /**
         * Test for FAILURE
         */
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $parentId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'child' => [
                    '$id' => Id::unique(),
                    '$permissions' => $foreignPermissions,
                    'name' => 'Foreign child',
                ],
            ],
        ]);

        $this->assertEquals($expected, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $parentId, $documentId), $headers, [
            'data' => [
                'child' => [
                    '$id' => Id::unique(),
                    '$permissions' => $foreignPermissions,
                    'name' => 'Foreign child',
                ],
            ],
        ]);

        $this->assertEquals($this->getSide() === 'client' ? 401 : 200, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $parentId, Id::unique()), $headers, [
            'data' => [
                'child' => [
                    '$id' => Id::unique(),
                    '$permissions' => $foreignPermissions,
                    'name' => 'Foreign child',
                ],
            ],
        ]);

        $this->assertEquals($this->getSide() === 'client' ? 401 : 200, $document['headers']['status-code']);
    }

    public function testCreateRelatedListPermissions(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $databaseId = $this->setupDatabase()['databaseId'];
        $keyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $containerPermissions = [
            Permission::read(Role::users()),
            Permission::create(Role::users()),
            Permission::update(Role::users()),
        ];

        $containers = [];
        foreach (['parent', 'child', 'grandchild'] as $name) {
            $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $keyHeaders, [
                $this->getContainerIdParam() => Id::unique(),
                'name' => $name,
                'permissions' => $containerPermissions,
                $this->getSecurityParam() => true,
            ]);
            $this->assertEquals(201, $container['headers']['status-code']);
            $containers[$name] = $container['body']['$id'];
        }

        foreach (['child', 'grandchild'] as $name) {
            $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containers[$name], 'string'), $keyHeaders, [
                'key' => 'name',
                'size' => 255,
                'required' => false,
            ]);
            $this->waitForAttribute($databaseId, $containers[$name], 'name');
        }

        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containers['parent'], 'relationship'), $keyHeaders, [
            $this->getRelatedIdParam() => $containers['child'],
            'type' => RelationshipType::OneToMany->value,
            'key' => 'children',
        ]);
        $this->assertEquals(202, $relationship['headers']['status-code']);
        $this->waitForAttribute($databaseId, $containers['parent'], 'children');

        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containers['child'], 'relationship'), $keyHeaders, [
            $this->getRelatedIdParam() => $containers['grandchild'],
            'type' => RelationshipType::OneToOne->value,
            'key' => 'grandchild',
        ]);
        $this->assertEquals(202, $relationship['headers']['status-code']);
        $this->waitForAttribute($databaseId, $containers['child'], 'grandchild');

        $ownPermissions = [Permission::read(Role::user($this->getUser()['$id']))];
        $foreignPermissions = [
            Permission::read(Role::team('relatedListTeam')),
            Permission::write(Role::user('relatedListUser')),
        ];
        $child = fn (array $permissions, array $grandchild = []) => array_filter([
            '$id' => Id::unique(),
            '$permissions' => $permissions,
            'name' => 'Child',
            'grandchild' => $grandchild,
        ]);
        $grandchild = fn (array $permissions) => [
            '$id' => Id::unique(),
            '$permissions' => $permissions,
            'name' => 'Grandchild',
        ];
        $expected = $this->getSide() === 'client' ? 401 : 201;

        /**
         * Test for SUCCESS
         */
        $documentId = Id::unique();
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containers['parent']), $headers, [
            $this->getRecordIdParam() => $documentId,
            'data' => [
                'children' => [
                    $child($ownPermissions),
                    $child($ownPermissions, $grandchild($ownPermissions)),
                ],
            ],
        ]);

        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertCount(2, $document['body']['children']);

        // Permissions a related document already has can be sent back unchanged.
        $existingId = Id::unique();
        $existingPermissions = [
            Permission::read(Role::team('relatedListTeam')),
            Permission::update(Role::user('relatedListUser')),
        ];
        $existing = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containers['child']), $keyHeaders, [
            $this->getRecordIdParam() => $existingId,
            'data' => ['name' => 'Existing'],
            'permissions' => $existingPermissions,
        ]);
        $this->assertEquals(201, $existing['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $containers['parent'], $documentId), $headers, [
            'data' => [
                'children' => [
                    [
                        '$id' => $existingId,
                        '$permissions' => $existingPermissions,
                        'name' => 'Linked',
                    ],
                ],
            ],
        ]);

        $this->assertEquals(200, $document['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containers['parent']), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'children' => [
                    $child($ownPermissions),
                    $child($foreignPermissions),
                ],
            ],
        ]);

        $this->assertEquals($expected, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containers['parent']), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'children' => [
                    $child($ownPermissions, $grandchild($foreignPermissions)),
                ],
            ],
        ]);

        $this->assertEquals($expected, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $containers['parent'], $documentId), $headers, [
            'data' => [
                'children' => [
                    [
                        '$id' => $existingId,
                        '$permissions' => array_merge($existingPermissions, [Permission::read(Role::team('relatedListOtherTeam'))]),
                        'name' => 'Linked',
                    ],
                ],
            ],
        ]);

        $this->assertEquals($this->getSide() === 'client' ? 401 : 200, $document['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $containers['parent'], Id::unique()), $headers, [
            'data' => [
                'children' => [
                    $child($ownPermissions, $grandchild($foreignPermissions)),
                ],
            ],
        ]);

        $this->assertEquals($this->getSide() === 'client' ? 401 : 200, $document['headers']['status-code']);
    }

    public function testOneToManyRelationship(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupOneToManyRelationship();
        $databaseId = $data['databaseId'];
        $personCollection = $data['personCollection'];
        $libraryCollection = $data['libraryCollection'];

        $libraryAttributesResponse = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $libraryCollection), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertIsArray($libraryAttributesResponse['body'][$this->getSchemaResource()]);
        $this->assertGreaterThanOrEqual(2, $libraryAttributesResponse['body']['total']);

        $libraryCollectionResponse = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $libraryCollection), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertIsArray($libraryCollectionResponse['body'][$this->getSchemaResource()]);
        $this->assertGreaterThanOrEqual(2, count($libraryCollectionResponse['body'][$this->getSchemaResource()]));

        $attribute = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $personCollection, '', 'libraries'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals('available', $attribute['body']['status']);
        $this->assertEquals('libraries', $attribute['body']['key']);
        $this->assertEquals('relationship', $attribute['body']['type']);
        $this->assertEquals(false, $attribute['body']['required']);
        $this->assertEquals(false, $attribute['body']['array']);
        $this->assertEquals('oneToMany', $attribute['body']['relationType']);
        $this->assertEquals(true, $attribute['body']['twoWay']);
        $this->assertEquals('person_one_to_many', $attribute['body']['twoWayKey']);

        $personDocId = Id::unique();
        $libraryDoc10Id = Id::unique();
        $libraryDoc11Id = Id::unique();

        $person2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $personCollection), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => $personDocId,
            'data' => [
                'fullName' => 'Ray Charles',
                'libraries' => [
                    [
                        '$id' => $libraryDoc10Id,
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                        'libraryName' => 'Library 10',
                    ],
                    [
                        '$id' => $libraryDoc11Id,
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                        'libraryName' => 'Library 11',
                    ]
                ],
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ]
        ]);

        $this->assertEquals(201, $person2['headers']['status-code']);
        $this->assertArrayHasKey('libraries', $person2['body']);
        $this->assertSame(2, count($person2['body']['libraries']));

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $personCollection, $person2['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['*', 'libraries.*'])->toString()
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayNotHasKey('$collection', $response['body']);
        $this->assertArrayHasKey('libraries', $response['body']);
        $this->assertSame(2, count($response['body']['libraries']));

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $libraryCollection, $libraryDoc11Id), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['person_one_to_many.$id'])->toString()
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('person_one_to_many', $response['body']);
        $this->assertEquals($personDocId, $response['body']['person_one_to_many']['$id']);

        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $personCollection, 'relationship', 'libraries'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'onDelete' => RelationshipDeleteAction::Cascade->value,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $attribute = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $personCollection, '', 'libraries'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals('available', $attribute['body']['status']);
        $this->assertEquals('libraries', $attribute['body']['key']);
        $this->assertEquals('relationship', $attribute['body']['type']);
        $this->assertEquals(false, $attribute['body']['required']);
        $this->assertEquals(false, $attribute['body']['array']);
        $this->assertEquals('oneToMany', $attribute['body']['relationType']);
        $this->assertEquals(true, $attribute['body']['twoWay']);
        $this->assertEquals(RelationshipDeleteAction::Cascade->value, $attribute['body']['onDelete']);
    }

    public function testManyToOneRelationship(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        // Create album collection
        $albums = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Albums',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        // Create album name attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $albums['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 255,
            'required' => true,
        ]);

        // Create artist collection
        $artists = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Artists',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        // Create artist name attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $artists['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 255,
            'required' => true,
        ]);

        // Create relationship
        $response = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $albums['body']['$id']) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $artists['body']['$id'],
            'type' => RelationshipType::ManyToOne->value,
            'twoWay' => true,
            'key' => 'artist',
            'twoWayKey' => 'albums',
        ]);
        $this->assertEquals(202, $response['headers']['status-code']);
        $this->assertEquals('artist', $response['body']['key']);
        $this->assertEquals('relationship', $response['body']['type']);
        $this->assertEquals(false, $response['body']['required']);
        $this->assertEquals(false, $response['body']['array']);
        $this->assertEquals('manyToOne', $response['body']['relationType']);
        $this->assertEquals(true, $response['body']['twoWay']);
        $this->assertEquals('albums', $response['body']['twoWayKey']);
        $this->assertEquals('restrict', $response['body']['onDelete']);

        $this->waitForAttribute($databaseId, $albums['body']['$id'], 'artist');

        $permissions = [
            Permission::read(Role::user($this->getUser()['$id'])),
            Permission::update(Role::user($this->getUser()['$id'])),
            Permission::delete(Role::user($this->getUser()['$id'])),
        ];

        // Create album
        $album = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $albums['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'album1',
            'permissions' => $permissions,
            'data' => [
                'name' => 'Album 1',
                'artist' => [
                    '$id' => Id::unique(),
                    'name' => 'Artist 1',
                ],
            ],
        ]);

        $this->assertEquals(201, $album['headers']['status-code']);
        $this->assertEquals('album1', $album['body']['$id']);
        $this->assertEquals('Album 1', $album['body']['name']);
        $this->assertEquals('Artist 1', $album['body']['artist']['name']);
        $this->assertEquals($permissions, $album['body']['$permissions']);
        $this->assertEquals($permissions, $album['body']['artist']['$permissions']);

        $album = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $albums['body']['$id'], 'album1'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['*', 'artist.name', 'artist.$permissions'])->toString()
            ]
        ]);

        $this->assertEquals(200, $album['headers']['status-code']);
        $this->assertEquals('album1', $album['body']['$id']);
        $this->assertEquals('Album 1', $album['body']['name']);
        $this->assertEquals('Artist 1', $album['body']['artist']['name']);
        $this->assertEquals($permissions, $album['body']['$permissions']);
        $this->assertEquals($permissions, $album['body']['artist']['$permissions']);

        $artist = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $artists['body']['$id'], $album['body']['artist']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['*', 'albums.$id', 'albums.name', 'albums.$permissions'])->toString()
            ]
        ]);

        $this->assertEquals(200, $artist['headers']['status-code']);
        $this->assertEquals('Artist 1', $artist['body']['name']);
        $this->assertEquals($permissions, $artist['body']['$permissions']);
        $this->assertSame(1, count($artist['body']['albums']));
        $this->assertEquals('album1', $artist['body']['albums'][0]['$id']);
        $this->assertEquals('Album 1', $artist['body']['albums'][0]['name']);
        $this->assertEquals($permissions, $artist['body']['albums'][0]['$permissions']);
    }

    public function testManyToManyRelationship(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        // Create sports collection
        $sports = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Sports',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        // Create sport name attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $sports['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 255,
            'required' => true,
        ]);

        // Create player collection
        $players = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Players',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        // Create player name attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $players['body']['$id']) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 255,
            'required' => true,
        ]);

        // Create relationship
        $response = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $sports['body']['$id']) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $players['body']['$id'],
            'type' => RelationshipType::ManyToMany->value,
            'twoWay' => true,
            'key' => 'players',
            'twoWayKey' => 'sports',
            'onDelete' => RelationshipDeleteAction::SetNull->value,
        ]);

        $this->assertEquals(202, $response['headers']['status-code']);
        $this->assertEquals('players', $response['body']['key']);
        $this->assertEquals('relationship', $response['body']['type']);
        $this->assertEquals(false, $response['body']['required']);
        $this->assertEquals(false, $response['body']['array']);
        $this->assertEquals('manyToMany', $response['body']['relationType']);
        $this->assertEquals(true, $response['body']['twoWay']);
        $this->assertEquals('sports', $response['body']['twoWayKey']);
        $this->assertEquals('setNull', $response['body']['onDelete']);

        $this->waitForAttribute($databaseId, $sports['body']['$id'], 'players');

        $permissions = [
            Permission::read(Role::user($this->getUser()['$id'])),
            Permission::update(Role::user($this->getUser()['$id'])),
        ];

        // Create sport
        $sport = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $sports['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'sport1',
            'permissions' => $permissions,
            'data' => [
                'name' => 'Sport 1',
                'players' => [
                    [
                        '$id' => 'player1',
                        'name' => 'Player 1',
                    ],
                    [
                        '$id' => 'player2',
                        'name' => 'Player 2',
                    ]
                ],
            ],
        ]);

        $this->assertEquals(201, $sport['headers']['status-code']);
        $this->assertEquals('sport1', $sport['body']['$id']);
        $this->assertEquals('Sport 1', $sport['body']['name']);
        $this->assertEquals('Player 1', $sport['body']['players'][0]['name']);
        $this->assertEquals('Player 2', $sport['body']['players'][1]['name']);
        $this->assertEquals($permissions, $sport['body']['$permissions']);
        $this->assertEquals($permissions, $sport['body']['players'][0]['$permissions']);
        $this->assertEquals($permissions, $sport['body']['players'][1]['$permissions']);

        $sport = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $sports['body']['$id'], 'sport1'), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['*', 'players.name', 'players.$permissions'])->toString()
            ]
        ]);

        $this->assertEquals(200, $sport['headers']['status-code']);
        $this->assertEquals('sport1', $sport['body']['$id']);
        $this->assertEquals('Sport 1', $sport['body']['name']);
        $this->assertEquals('Player 1', $sport['body']['players'][0]['name']);
        $this->assertEquals('Player 2', $sport['body']['players'][1]['name']);
        $this->assertEquals($permissions, $sport['body']['$permissions']);
        $this->assertEquals($permissions, $sport['body']['players'][0]['$permissions']);
        $this->assertEquals($permissions, $sport['body']['players'][1]['$permissions']);

        $player = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $players['body']['$id'], $sport['body']['players'][0]['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['*', 'sports.$id', 'sports.name', 'sports.$permissions'])->toString()
            ]
        ]);

        $this->assertEquals(200, $player['headers']['status-code']);
        $this->assertEquals('Player 1', $player['body']['name']);
        $this->assertEquals($permissions, $player['body']['$permissions']);
        $this->assertSame(1, count($player['body']['sports']));
        $this->assertEquals('sport1', $player['body']['sports'][0]['$id']);
        $this->assertEquals('Sport 1', $player['body']['sports'][0]['name']);
        $this->assertEquals($permissions, $player['body']['sports'][0]['$permissions']);
    }

    public function testValidateOperators(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupOneToManyRelationship();

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['personCollection']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::isNotNull('$id')->toString(),
                Query::select(['*', 'libraries.*'])->toString(),
                Query::startsWith('fullName', 'Stevie')->toString(),
                Query::endsWith('fullName', 'Wonder')->toString(),
                Query::between('$createdAt', '1975-12-06', '2050-12-01')->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(1, count($response['body'][$this->getRecordResource()]));
        $this->assertNotEmpty($response['body'][$this->getRecordResource()][0]['$id']);
        $this->assertEquals('Stevie Wonder', $response['body'][$this->getRecordResource()][0]['fullName']);
        $this->assertSame(2, count($response['body'][$this->getRecordResource()][0]['libraries']));

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['personCollection']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::isNotNull('$id')->toString(),
                Query::isNull('fullName')->toString(),
                Query::select(['fullName'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, count($response['body'][$this->getRecordResource()]));
        $this->assertEquals(null, $response['body'][$this->getRecordResource()][0]['fullName']);
        $this->assertArrayNotHasKey("libraries", $response['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('$databaseId', $response['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey($this->getContainerIdResponseKey(), $response['body'][$this->getRecordResource()][0]);
    }

    public function testSelectQueries(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupOneToManyRelationship();

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['personCollection']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('fullName', ['Stevie Wonder'])->toString(),
                Query::select(['fullName'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayNotHasKey('libraries', $response['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey('$databaseId', $response['body'][$this->getRecordResource()][0]);
        $this->assertArrayHasKey($this->getContainerIdResponseKey(), $response['body'][$this->getRecordResource()][0]);

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['personCollection']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['libraries.*', '$id'])->toString(),
            ],
        ]);
        $document = $response['body'][$this->getRecordResource()][0];
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('libraries', $document);
        $this->assertArrayHasKey('$databaseId', $document);
        $this->assertArrayHasKey($this->getContainerIdResponseKey(), $document);

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['personCollection'], $document['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['fullName', '$id'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('fullName', $response['body']);
        $this->assertArrayNotHasKey('libraries', $response['body']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testOrQueries(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Or queries'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('Or queries', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $presidents = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'USA Presidents',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $presidents['headers']['status-code']);
        $this->assertEquals($presidents['body']['name'], 'USA Presidents');

        // Create Attributes (only for adapters that support attributes)
        if ($this->getSupportForAttributes()) {
            $firstName = $this->createAttribute($databaseId, $presidents['body']['$id'], 'string', [
                'key' => 'first_name',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $firstName['headers']['status-code']);

            $lastName = $this->createAttribute($databaseId, $presidents['body']['$id'], 'string', [
                'key' => 'last_name',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $lastName['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $presidents['body']['$id']);
        }

        $document1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $presidents['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'first_name' => 'Donald',
                'last_name' => 'Trump',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $document1['headers']['status-code']);

        $document2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $presidents['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'first_name' => 'George',
                'last_name' => 'Bush',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $document2['headers']['status-code']);

        $document3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $presidents['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'first_name' => 'Joe',
                'last_name' => 'Biden',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $document3['headers']['status-code']);

        $documents = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $presidents['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::select(['first_name', 'last_name'])->toString(),
                    Query::or([
                        Query::equal('first_name', ['Donald']),
                        Query::equal('last_name', ['Bush'])
                    ])->toString(),
                    Query::limit(999)->toString(),
                    Query::offset(0)->toString()
                ],
            ]
        );

        $this->assertEquals(200, $documents['headers']['status-code']);
        $this->assertCount(2, $documents['body'][$this->getRecordResource()]);
    }

    /**
     * @return void
     * @throws \Exception
     */
    public function testUpdateWithExistingRelationships(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        $collection1 = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Collection1',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collection2 = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Collection2',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collection1 = $collection1['body']['$id'];
        $collection2 = $collection2['body']['$id'];

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collection1) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => '49',
            'required' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collection2) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => '49',
            'required' => true,
        ]);

        $this->waitForAttribute($databaseId, $collection1, 'name');
        $this->waitForAttribute($databaseId, $collection2, 'name');

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collection1) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $collection2,
            'type' => RelationshipType::OneToMany->value,
            'twoWay' => true,
            'key' => 'collection2'
        ]);

        $this->waitForAttribute($databaseId, $collection1, 'collection2');
        $this->waitForAttribute($databaseId, $collection2, $collection1);

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collection1), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id']
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Document 1',
                'collection2' => [
                    [
                        'name' => 'Document 2',
                    ],
                ],
            ],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);

        $update = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collection1, $document['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id']
        ], $this->getHeaders()), [
            'data' => [
                'name' => 'Document 1 Updated',
            ],
        ]);

        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertSame('Document 1 Updated', $update['body']['name']);

        $updated = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collection1, $document['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id']
        ], $this->getHeaders()), [
            'queries' => [Query::select(['*', 'collection2.*'])->toString()],
        ]);
        $this->assertCount(1, $updated['body']['collection2'], 'Updating the document must keep its existing related document');
    }

    public function testMalformedRelationshipValuesAreRejected(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $fixture = $this->setupAlbumArtistRelationship();
        $databaseId = $fixture['databaseId'];
        $albumsId = $fixture['albumsId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $album = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $albumsId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Album'],
        ]);
        $this->assertSame(201, $album['headers']['status-code']);

        $malformed = [
            'a scalar' => 12345,
            'a malformed nested ID' => ['$id' => 'bad id!!', 'name' => 'Artist'],
            'a malformed related document ID' => 'bad id!!',
        ];

        foreach ($malformed as $shape => $artist) {
            $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $albumsId), $headers, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => ['name' => 'Album', 'artist' => $artist],
            ]);
            $this->assertSame(400, $created['headers']['status-code'], "create with {$shape}");
            $this->assertSame(Exception::RELATIONSHIP_VALUE_INVALID, $created['body']['type'], "create with {$shape}");

            $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $albumsId, $album['body']['$id']), $headers, [
                'data' => ['artist' => $artist],
            ]);
            $this->assertSame(400, $updated['headers']['status-code'], "update with {$shape}");
            $this->assertSame(Exception::RELATIONSHIP_VALUE_INVALID, $updated['body']['type'], "update with {$shape}");

            $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $albumsId, Id::unique()), $headers, [
                'data' => ['name' => 'Album', 'artist' => $artist],
            ]);
            $this->assertSame(400, $upserted['headers']['status-code'], "upsert with {$shape}");
            $this->assertSame(Exception::RELATIONSHIP_VALUE_INVALID, $upserted['body']['type'], "upsert with {$shape}");
        }

        $artists = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $fixture['artistsId']), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertSame(200, $artists['headers']['status-code']);
        $this->assertSame(0, $artists['body']['total'], 'a rejected payload must not create a related document');
    }

    public function testNestedUniqueIdsCreateDistinctRelatedDocuments(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $fixture = $this->setupAlbumArtistRelationship();
        $databaseId = $fixture['databaseId'];
        $albumsId = $fixture['albumsId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $albumIds = [];
        foreach (['Artist 1', 'Artist 2'] as $artistName) {
            $album = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $albumsId), $headers, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'name' => 'Album by ' . $artistName,
                    'artist' => ['$id' => 'unique()', 'name' => $artistName],
                ],
            ]);
            $this->assertSame(201, $album['headers']['status-code']);
            $albumIds[$artistName] = $album['body']['$id'];
        }

        $this->assertSame(['Artist 1', 'Artist 2'], $this->nestedArtistNames($fixture), 'each create must get its own related document');
        $first = $this->nestedAlbumArtist($fixture, $albumIds['Artist 1']);
        $second = $this->nestedAlbumArtist($fixture, $albumIds['Artist 2']);
        $this->assertSame('Artist 1', $first['name'], 'a later create must not overwrite an earlier related document');
        $this->assertSame('Artist 2', $second['name']);
        $this->assertNotSame($first['$id'], $second['$id']);

        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $albumsId, $albumIds['Artist 1']), $headers, [
            'data' => [
                'artist' => ['$id' => 'unique()', 'name' => 'Artist 3'],
            ],
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);

        $third = $this->nestedAlbumArtist($fixture, $albumIds['Artist 1']);
        $this->assertSame('Artist 3', $third['name']);
        $this->assertNotContains($third['$id'], [$first['$id'], $second['$id']], 'an update must add a new related document');
        $this->assertSame(['Artist 1', 'Artist 2', 'Artist 3'], $this->nestedArtistNames($fixture));

        $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $albumsId, Id::unique()), $headers, [
            'data' => [
                'name' => 'Album by Artist 4',
                'artist' => ['$id' => 'unique()', 'name' => 'Artist 4'],
            ],
        ]);
        $this->assertSame(200, $upserted['headers']['status-code']);

        $fourth = $this->nestedAlbumArtist($fixture, $upserted['body']['$id']);
        $this->assertSame('Artist 4', $fourth['name']);
        $this->assertNotContains($fourth['$id'], [$first['$id'], $second['$id'], $third['$id']], 'an upsert must add a new related document');
        $this->assertSame(['Artist 1', 'Artist 2', 'Artist 3', 'Artist 4'], $this->nestedArtistNames($fixture));
        $this->assertSame('Artist 2', $this->nestedAlbumArtist($fixture, $albumIds['Artist 2'])['name']);
    }

    public function testStagedWritesGiveNestedDocumentsGeneratedIds(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $fixture = $this->setupAlbumArtistRelationship();
        $databaseId = $fixture['databaseId'];
        $albumsId = $fixture['albumsId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $existingId = Id::unique();
        $existing = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $albumsId), $headers, [
            $this->getRecordIdParam() => $existingId,
            'data' => ['name' => 'Album 0'],
        ]);
        $this->assertSame(201, $existing['headers']['status-code']);

        $transaction = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $headers);
        $this->assertSame(201, $transaction['headers']['status-code']);
        $transactionId = $transaction['body']['$id'];

        $createdId = Id::unique();
        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $albumsId), $headers, [
            $this->getRecordIdParam() => $createdId,
            'data' => [
                'name' => 'Album 1',
                'artist' => ['$id' => 'unique()', 'name' => 'Staged 1'],
            ],
            'transactionId' => $transactionId,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);

        $updated = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $albumsId, $existingId), $headers, [
            'data' => [
                'artist' => ['$id' => 'unique()', 'name' => 'Staged 2'],
            ],
            'transactionId' => $transactionId,
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);

        $upsertedId = Id::unique();
        $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $albumsId, $upsertedId), $headers, [
            'data' => [
                'name' => 'Album 2',
                'artist' => ['$id' => 'unique()', 'name' => 'Staged 3'],
            ],
            'transactionId' => $transactionId,
        ]);
        $this->assertSame(201, $upserted['headers']['status-code']);

        $committed = $this->client->call(Client::METHOD_PATCH, $this->getTransactionUrl($transactionId), $headers, [
            'commit' => true,
        ]);
        $this->assertSame(200, $committed['headers']['status-code']);
        $this->assertSame('committed', $committed['body']['status']);

        $this->assertSame(['Staged 1', 'Staged 2', 'Staged 3'], $this->nestedArtistNames($fixture), 'each staged write must commit its own related document');
        $first = $this->nestedAlbumArtist($fixture, $createdId);
        $second = $this->nestedAlbumArtist($fixture, $existingId);
        $third = $this->nestedAlbumArtist($fixture, $upsertedId);
        $this->assertSame('Staged 1', $first['name'], 'a staged create must link the related document it staged');
        $this->assertSame('Staged 2', $second['name'], 'a staged update must link the related document it staged');
        $this->assertSame('Staged 3', $third['name'], 'a staged upsert must link the related document it staged');
        $this->assertCount(3, \array_unique([$first['$id'], $second['$id'], $third['$id']]), 'staged writes must not share a related document');
        $this->assertSame($first['$id'], $created['body']['artist']['$id'] ?? null, 'a staged create logs the related document under the ID it commits');
        $this->assertSame($third['$id'], $upserted['body']['artist']['$id'] ?? null, 'a staged upsert logs the related document under the ID it commits');
    }

    public function testNestedDocumentWithoutIdCannotSetItsSequence(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $fixture = $this->setupAlbumArtistRelationship();
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $album = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($fixture['databaseId'], $fixture['albumsId']), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Album',
                'artist' => ['name' => 'Artist', '$sequence' => '987654321'],
            ],
        ]);
        $this->assertSame(201, $album['headers']['status-code']);

        $artistId = $this->nestedAlbumArtist($fixture, $album['body']['$id'])['$id'];
        $artist = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($fixture['databaseId'], $fixture['artistsId'], $artistId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertSame(200, $artist['headers']['status-code']);
        $this->assertSame('Artist', $artist['body']['name']);
        $this->assertNotSame('987654321', $artist['body']['$sequence'], 'a client must not choose the internal sequence of a related document');
    }

    public function testNestedCreateAndUpsertWriteEveryLevel(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $fixture = $this->setupAuthorBookChapterRelationship();
        $databaseId = $fixture['databaseId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $createdId = Id::unique();
        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $fixture['authorsId']), $headers, [
            $this->getRecordIdParam() => $createdId,
            'data' => [
                'name' => 'Author 1',
                'books' => [
                    ['$id' => 'book1', 'name' => 'Book 1', 'chapters' => [['name' => 'Chapter 1'], ['name' => 'Chapter 2']]],
                    ['$id' => 'book2', 'name' => 'Book 2', 'chapters' => [['name' => 'Chapter 3']]],
                ],
            ],
        ]);
        $this->assertSame(201, $created['headers']['status-code'], 'a create with related documents two levels deep must succeed');
        $this->assertSame(['Book 1', 'Book 2'], $this->relatedNames($databaseId, $fixture['authorsId'], $createdId, 'books'));
        $this->assertSame(['Chapter 1', 'Chapter 2'], $this->relatedNames($databaseId, $fixture['booksId'], 'book1', 'chapters'));
        $this->assertSame(['Chapter 3'], $this->relatedNames($databaseId, $fixture['booksId'], 'book2', 'chapters'));

        $upsertedId = Id::unique();
        $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $fixture['authorsId'], $upsertedId), $headers, [
            'data' => [
                'name' => 'Author 2',
                'books' => [
                    ['$id' => 'book3', 'name' => 'Book 3', 'chapters' => [['name' => 'Chapter 4']]],
                ],
            ],
        ]);
        $this->assertSame(200, $upserted['headers']['status-code'], 'an upsert with related documents two levels deep must succeed');
        $this->assertSame(['Book 3'], $this->relatedNames($databaseId, $fixture['authorsId'], $upsertedId, 'books'));
        $this->assertSame(['Chapter 4'], $this->relatedNames($databaseId, $fixture['booksId'], 'book3', 'chapters'));

        $this->assertSame(3, $this->countRecords($databaseId, $fixture['booksId']));
        $this->assertSame(4, $this->countRecords($databaseId, $fixture['chaptersId']));
    }

    public function testFailedNestedCreateLeavesNoRelatedDocuments(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $fixture = $this->setupAuthorBookChapterRelationship();
        $databaseId = $fixture['databaseId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $invalidName = \str_repeat('a', 129);

        $failures = [
            'an invalid second related document' => [
                ['name' => 'Book 1', 'chapters' => [['name' => 'Chapter 1']]],
                ['name' => $invalidName],
            ],
            'an invalid related document two levels deep' => [
                ['name' => 'Book 1', 'chapters' => [['name' => 'Chapter 1']]],
                ['name' => 'Book 2', 'chapters' => [['name' => 'Chapter 2'], ['name' => $invalidName]]],
            ],
        ];

        foreach ($failures as $failure => $books) {
            $authorId = Id::unique();
            $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $fixture['authorsId']), $headers, [
                $this->getRecordIdParam() => $authorId,
                'data' => ['name' => 'Author', 'books' => $books],
            ]);
            $this->assertSame(400, $created['headers']['status-code'], "create with {$failure}");
            $this->assertSame($this->getStructureExceptionType(), $created['body']['type'], "create with {$failure}");
            $this->assertRecordMissing($databaseId, $fixture['authorsId'], $authorId, "create with {$failure}");
            $this->assertSame(0, $this->countRecords($databaseId, $fixture['booksId']), "create with {$failure} must not leave related documents written before the failure");
            $this->assertSame(0, $this->countRecords($databaseId, $fixture['chaptersId']), "create with {$failure} must not leave nested related documents written before the failure");
        }
    }

    public function testFailedNestedUpsertLeavesNoRelatedDocuments(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $fixture = $this->setupAuthorBookChapterRelationship();
        $databaseId = $fixture['databaseId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $books = [
            ['name' => 'Book 1', 'chapters' => [['name' => 'Chapter 1']]],
            ['name' => 'Book 2', 'chapters' => [['name' => \str_repeat('a', 129)]]],
        ];

        $newId = Id::unique();
        $inserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $fixture['authorsId'], $newId), $headers, [
            'data' => ['name' => 'Author', 'books' => $books],
        ]);
        $this->assertSame(400, $inserted['headers']['status-code'], 'an upsert that inserts');
        $this->assertSame($this->getStructureExceptionType(), $inserted['body']['type']);
        $this->assertRecordMissing($databaseId, $fixture['authorsId'], $newId, 'an upsert that inserts');

        $existingId = Id::unique();
        $existing = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $fixture['authorsId']), $headers, [
            $this->getRecordIdParam() => $existingId,
            'data' => ['name' => 'Author'],
        ]);
        $this->assertSame(201, $existing['headers']['status-code']);

        $updated = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $fixture['authorsId'], $existingId), $headers, [
            'data' => ['name' => 'Author renamed', 'books' => $books],
        ]);
        $this->assertSame(400, $updated['headers']['status-code'], 'an upsert that updates');
        $this->assertSame($this->getStructureExceptionType(), $updated['body']['type']);

        $author = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $fixture['authorsId'], $existingId), $this->getServerHeaders());
        $this->assertSame(200, $author['headers']['status-code']);
        $this->assertSame('Author', $author['body']['name'], 'a failed upsert must not change the stored document');
        $this->assertSame([], $this->relatedNames($databaseId, $fixture['authorsId'], $existingId, 'books'));

        $this->assertSame(0, $this->countRecords($databaseId, $fixture['booksId']), 'a failed upsert must not leave related documents written before the failure');
        $this->assertSame(0, $this->countRecords($databaseId, $fixture['chaptersId']), 'a failed upsert must not leave nested related documents written before the failure');
    }

    public function testWritesWithoutRelationshipsAreUnchanged(): void
    {
        $databaseId = $this->setupDatabase()['databaseId'];
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $this->getServerHeaders(), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'notes',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        if ($this->getSupportForAttributes()) {
            $attribute = $this->createAttribute($databaseId, $collectionId, 'string', ['key' => 'name', 'size' => 128, 'required' => false]);
            $this->assertSame(202, $attribute['headers']['status-code']);
            $this->waitForAttribute($databaseId, $collectionId, 'name');
        }

        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $created = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => 'note1',
            'data' => ['name' => 'Note 1'],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame('Note 1', $created['body']['name']);

        $upserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $collectionId, 'note2'), $headers, [
            'data' => ['name' => 'Note 2'],
        ]);
        $this->assertSame(200, $upserted['headers']['status-code']);
        $this->assertSame('Note 2', $upserted['body']['name']);

        $bulk = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $this->getServerHeaders(), [
            $this->getRecordResource() => [
                ['$id' => 'note3', 'name' => 'Note 3'],
                ['$id' => 'note4', 'name' => 'Note 4'],
            ],
        ]);
        $this->assertSame(201, $bulk['headers']['status-code']);
        $this->assertSame(2, $bulk['body']['total']);
        $this->assertSame(['note3', 'note4'], \array_column($bulk['body'][$this->getRecordResource()], '$id'));

        $bulkUpserted = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $collectionId), $this->getServerHeaders(), [
            $this->getRecordResource() => [
                ['$id' => 'note4', 'name' => 'Note 4 renamed'],
                ['$id' => 'note5', 'name' => 'Note 5'],
            ],
        ]);
        $this->assertSame(200, $bulkUpserted['headers']['status-code']);
        $this->assertSame(2, $bulkUpserted['body']['total']);

        $this->assertSame(5, $this->countRecords($databaseId, $collectionId));
    }

    /**
     * @return array{databaseId: string, authorsId: string, booksId: string, chaptersId: string}
     */
    private function setupAuthorBookChapterRelationship(): array
    {
        $databaseId = $this->setupDatabase()['databaseId'];

        $ids = [];
        foreach (['authors', 'books', 'chapters'] as $name) {
            $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $this->getServerHeaders(), [
                $this->getContainerIdParam() => Id::unique(),
                'name' => $name,
                $this->getSecurityParam() => true,
                'permissions' => [
                    Permission::create(Role::user($this->getUser()['$id'])),
                    Permission::read(Role::user($this->getUser()['$id'])),
                    Permission::update(Role::user($this->getUser()['$id'])),
                ],
            ]);
            $this->assertSame(201, $collection['headers']['status-code']);
            $ids[$name] = $collection['body']['$id'];

            $attribute = $this->createAttribute($databaseId, $ids[$name], 'string', ['key' => 'name', 'size' => 128, 'required' => false]);
            $this->assertSame(202, $attribute['headers']['status-code']);
            $this->waitForAttribute($databaseId, $ids[$name], 'name');
        }

        foreach ([['authors', 'books'], ['books', 'chapters']] as [$parent, $child]) {
            $relationship = $this->createAttribute($databaseId, $ids[$parent], 'relationship', [
                $this->getRelatedIdParam() => $ids[$child],
                'type' => RelationshipType::OneToMany->value,
                'key' => $child,
                'twoWay' => false,
                'onDelete' => RelationshipDeleteAction::SetNull->value,
            ]);
            $this->assertSame(202, $relationship['headers']['status-code']);
            $this->waitForAttribute($databaseId, $ids[$parent], $child);
        }

        return ['databaseId' => $databaseId, 'authorsId' => $ids['authors'], 'booksId' => $ids['books'], 'chaptersId' => $ids['chapters']];
    }

    /**
     * @return array<string, string>
     */
    private function getServerHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
    }

    private function getStructureExceptionType(): string
    {
        return $this->getRecordResource() === 'rows'
            ? Exception::ROW_INVALID_STRUCTURE
            : Exception::DOCUMENT_INVALID_STRUCTURE;
    }

    private function countRecords(string $databaseId, string $collectionId): int
    {
        $records = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), $this->getServerHeaders(), [
            'queries' => [Query::limit(100)->toString()],
        ]);
        $this->assertSame(200, $records['headers']['status-code']);

        return $records['body']['total'];
    }

    private function assertRecordMissing(string $databaseId, string $collectionId, string $recordId, string $message): void
    {
        $record = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $recordId), $this->getServerHeaders());
        $this->assertSame(404, $record['headers']['status-code'], "{$message} must not write the document");
    }

    /**
     * @return list<string>
     */
    private function relatedNames(string $databaseId, string $collectionId, string $recordId, string $key): array
    {
        $record = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $recordId), $this->getServerHeaders(), [
            'queries' => [Query::select(['name', $key . '.*'])->toString()],
        ]);
        $this->assertSame(200, $record['headers']['status-code']);

        $names = \array_column($record['body'][$key] ?? [], 'name');
        \sort($names);

        return $names;
    }

    /**
     * @return array{databaseId: string, albumsId: string, artistsId: string}
     */
    private function setupAlbumArtistRelationship(): array
    {
        $databaseId = $this->setupDatabase()['databaseId'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $ids = [];
        foreach (['albums', 'artists'] as $name) {
            $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
                $this->getContainerIdParam() => Id::unique(),
                'name' => $name,
                $this->getSecurityParam() => true,
                'permissions' => [
                    Permission::create(Role::user($this->getUser()['$id'])),
                    Permission::read(Role::user($this->getUser()['$id'])),
                    Permission::update(Role::user($this->getUser()['$id'])),
                ],
            ]);
            $this->assertSame(201, $collection['headers']['status-code']);
            $ids[$name] = $collection['body']['$id'];

            $attribute = $this->createAttribute($databaseId, $ids[$name], 'string', ['key' => 'name', 'size' => 128, 'required' => false]);
            $this->assertSame(202, $attribute['headers']['status-code']);
            $this->waitForAttribute($databaseId, $ids[$name], 'name');
        }

        $relationship = $this->createAttribute($databaseId, $ids['albums'], 'relationship', [
            $this->getRelatedIdParam() => $ids['artists'],
            'type' => RelationshipType::ManyToOne->value,
            'key' => 'artist',
            'twoWay' => false,
            'onDelete' => RelationshipDeleteAction::SetNull->value,
        ]);
        $this->assertSame(202, $relationship['headers']['status-code']);
        $this->waitForAttribute($databaseId, $ids['albums'], 'artist');

        return ['databaseId' => $databaseId, 'albumsId' => $ids['albums'], 'artistsId' => $ids['artists']];
    }

    /**
     * @param array{databaseId: string, albumsId: string, artistsId: string} $fixture
     * @return list<string>
     */
    private function nestedArtistNames(array $fixture): array
    {
        $artists = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($fixture['databaseId'], $fixture['artistsId']), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [Query::limit(100)->toString()],
        ]);
        $this->assertSame(200, $artists['headers']['status-code']);

        $names = [];
        foreach ($artists['body'][$this->getRecordResource()] as $artist) {
            $this->assertNotSame('unique()', $artist['$id'], 'the unique() placeholder must never be stored as an ID');
            $names[] = $artist['name'];
        }
        \sort($names);

        return $names;
    }

    /**
     * @param array{databaseId: string, albumsId: string, artistsId: string} $fixture
     * @return array<string, mixed>
     */
    private function nestedAlbumArtist(array $fixture, string $albumId): array
    {
        $album = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($fixture['databaseId'], $fixture['albumsId'], $albumId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [Query::select(['name', 'artist.*'])->toString()],
        ]);
        $this->assertSame(200, $album['headers']['status-code']);
        $this->assertIsArray($album['body']['artist'] ?? null);
        $this->assertNotSame('unique()', $album['body']['artist']['$id']);

        return $album['body']['artist'];
    }

    public function testTimeout(): void
    {
        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Slow Queries',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);

        $data = [
            '$id' => $collection['body']['$id'],
            'databaseId' => $databaseId,
        ];

        // Create attribute only on adapters that support attributes; DocumentsDB can still store the field schemalessly
        if ($this->getSupportForAttributes()) {
            $longtext = $this->createAttribute($data['databaseId'], $data['$id'], 'string', [
                'key' => 'longtext',
                'size' => 100000000,
                'required' => false,
                'default' => null,
            ]);

            $this->assertEquals(202, $longtext['headers']['status-code']);

            $this->waitForAttribute($data['databaseId'], $data['$id'], 'longtext');
        }

        // The fixture is ~12MB, just under Swoole's 12MiB package_max_length /
        // output_buffer_size. Ten concurrent HTTP creates of that size never
        // complete under paratest (curl: 0 bytes, 120s) — isolated they take ~1s
        // each. A 1MiB slice plus contains() still exceeds statement_timeout=1ms
        // (notEqual on 1MiB returned 200 on DocumentsDB).
        $longtext = substr(file_get_contents(__DIR__ . '/../../../resources/longtext.txt'), 0, 1024 * 1024);

        for ($i = 0; $i < 10; $i++) {
            $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($data['databaseId'], $data['$id']), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'longtext' => $longtext,
                ],
                'permissions' => [
                    Permission::read(Role::user($this->getUser()['$id'])),
                    Permission::update(Role::user($this->getUser()['$id'])),
                    Permission::delete(Role::user($this->getUser()['$id'])),
                ]
            ]);
            $this->assertEquals(201, $document['headers']['status-code']);
        }

        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($data['databaseId'], $data['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-timeout' => 1,
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('longtext', ['needle-that-does-not-exist'])->toString(),
            ],
        ]);

        $this->assertEquals(408, $response['headers']['status-code']);

        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($data['databaseId'], $data['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    /**
     * @throws \Exception
     */
    public function testIncrementAttribute(): void
    {
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'CounterDatabase'
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'CounterCollection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $collectionId = $collection['body']['$id'];

        // Add integer attribute only when supported; schemaless adapters (e.g. documentsdb)
        // can still store the field without a predefined attribute.
        if ($this->getSupportForAttributes()) {
            $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'count',
                'required' => true,
            ]);

            $this->waitForAttribute($databaseId, $collectionId, 'count');
        }

        // Create document with initial count = 5
        $doc = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'count' => 5
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $doc['headers']['status-code']);

        $docId = $doc['body']['$id'];

        // Increment by default 1
        $inc = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $docId) . "/count/increment", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));
        $this->assertEquals(200, $inc['headers']['status-code']);
        $this->assertEquals(6, $inc['body']['count']);
        $this->assertEquals($collectionId, $inc['body'][$this->getContainerIdResponseKey()]);
        $this->assertEquals($databaseId, $inc['body']['$databaseId']);

        // Verify count = 6
        $get = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $docId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(6, $get['body']['count']);

        // Increment by custom value 4
        $inc2 = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $docId) . "/count/increment", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'value' => 4
        ]);
        $this->assertEquals(200, $inc2['headers']['status-code']);
        $this->assertEquals(10, $inc2['body']['count']);

        $get2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $docId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(10, $get2['body']['count']);

        // Test max limit exceeded
        $err = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $docId) . "/count/increment", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), ['max' => 8]);
        $this->assertEquals(400, $err['headers']['status-code']);

        // Test attribute not found
        $notFound = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $docId) . "/unknown/increment", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));
        $this->assertEquals(
            $this->getSupportForAttributes() ? 404 : 200,
            $notFound['headers']['status-code']
        );

        // Test increment with value 0
        $inc3 = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $docId) . "/count/increment", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'value' => 0
        ]);
        $this->assertEquals(400, $inc3['headers']['status-code']);
    }

    public function testIncrementAndDecrementBoundAFractionalLimitOnAnIntegerAtItsWholePart(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'FractionalBoundDatabase',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'FractionalBoundCollection',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);
        $collectionId = $collection['body']['$id'];

        if ($this->getSupportForAttributes()) {
            $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', $headers, [
                'key' => 'count',
                'required' => true,
            ]);
            $this->waitForAttribute($databaseId, $collectionId, 'count');
        }

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['count' => 8],
        ]);
        $this->assertSame(201, $document['headers']['status-code']);
        $url = $this->getRecordUrl($databaseId, $collectionId, $document['body']['$id']);

        $increased = $this->client->call(Client::METHOD_PATCH, $url . '/count/increment', $headers, [
            'value' => 2,
            'max' => 10.5,
        ]);
        $this->assertSame(200, $increased['headers']['status-code'], 'a fractional max on an integer admits the integers up to its whole part');
        $this->assertSame(10, $increased['body']['count']);

        $pastMax = $this->client->call(Client::METHOD_PATCH, $url . '/count/increment', $headers, [
            'value' => 1,
            'max' => 10.5,
        ]);
        $this->assertSame(400, $pastMax['headers']['status-code'], 'an increment past the whole part of the max is refused');

        $decreased = $this->client->call(Client::METHOD_PATCH, $url . '/count/decrement', $headers, [
            'value' => 7,
            'min' => 2.5,
        ]);
        $this->assertSame(200, $decreased['headers']['status-code'], 'a fractional min on an integer admits the integers down to its whole part above it');
        $this->assertSame(3, $decreased['body']['count']);

        $pastMin = $this->client->call(Client::METHOD_PATCH, $url . '/count/decrement', $headers, [
            'value' => 1,
            'min' => 2.5,
        ]);
        $this->assertSame(400, $pastMin['headers']['status-code'], 'a decrement past the whole part of the min is refused');

        $stored = $this->client->call(Client::METHOD_GET, $url, $headers);
        $this->assertSame(200, $stored['headers']['status-code']);
        $this->assertSame(3, $stored['body']['count']);
    }

    public function testIncrementAndDecrementPastTheColumnRangeNameTheColumnBound(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Attributes are not supported by this database adapter');
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, $this->getDatabaseUrl(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'ColumnBoundDatabase',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'ColumnBoundCollection',
            'permissions' => [Permission::read(Role::any()), Permission::create(Role::any()), Permission::update(Role::any())],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $column = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', $headers, [
            'key' => 'b',
            'required' => true,
            'min' => 0,
            'max' => 10,
        ]);
        $this->assertSame(202, $column['headers']['status-code'], $column['body']['message'] ?? '');
        $this->waitForAttribute($databaseId, $collectionId, 'b');

        $record = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['b' => 5],
        ]);
        $this->assertSame(201, $record['headers']['status-code']);
        $url = $this->getRecordUrl($databaseId, $collectionId, $record['body']['$id']);
        $field = $this->getRecordResource() === 'rows' ? 'Column' : 'Attribute';

        $increased = $this->client->call(Client::METHOD_PATCH, $url . '/b/increment', $headers, ['value' => 6]);
        $this->assertSame(400, $increased['headers']['status-code'], \json_encode($increased['body']) ?: '');
        $this->assertSame($field . ' "b" has reached the maximum value of 10', $increased['body']['message']);

        $decreased = $this->client->call(Client::METHOD_PATCH, $url . '/b/decrement', $headers, ['value' => 8]);
        $this->assertSame(400, $decreased['headers']['status-code'], \json_encode($decreased['body']) ?: '');
        $this->assertSame($field . ' "b" has reached the minimum value of 0', $decreased['body']['message']);

        $tighter = $this->client->call(Client::METHOD_PATCH, $url . '/b/increment', $headers, ['value' => 4, 'max' => 8]);
        $this->assertSame(400, $tighter['headers']['status-code']);
        $this->assertSame($field . ' "b" has reached the maximum value of 8', $tighter['body']['message'], 'a request bound tighter than the column is the one reached');

        $looser = $this->client->call(Client::METHOD_PATCH, $url . '/b/increment', $headers, ['value' => 6, 'max' => 20]);
        $this->assertSame(400, $looser['headers']['status-code']);
        $this->assertSame($field . ' "b" has reached the maximum value of 10', $looser['body']['message'], 'a request bound looser than the column leaves the column bound');

        $big = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/bigint', $headers, [
            'key' => 'big',
            'required' => false,
        ]);
        $this->assertSame(202, $big['headers']['status-code'], $big['body']['message'] ?? '');
        $this->waitForAttribute($databaseId, $collectionId, 'big');
        $this->assertSame(200, $this->client->call(Client::METHOD_PATCH, $url, $headers, ['data' => ['big' => 5]])['headers']['status-code']);

        $fractional = $this->client->call(Client::METHOD_PATCH, $url . '/big/increment', $headers, ['value' => 4, 'max' => 8.5]);
        $this->assertSame(400, $fractional['headers']['status-code'], \json_encode($fractional['body']) ?: '');
        $this->assertSame($field . ' "big" has reached the maximum value of 8', $fractional['body']['message'], 'a fractional bound on a big integer is reported as the whole bound the database holds it to');

        $stored = $this->client->call(Client::METHOD_GET, $url, $headers);
        $this->assertSame(5, $stored['body']['b']);
    }

    public function testFractionalIncrementAndDecrementOnAnIntegerRoundHalfAwayFromZero(): void
    {
        if (!$this->getSupportForAttributes()) {
            $this->markTestSkipped('Rounding applies to declared integer attributes only.');
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'FractionalChangeDatabase',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'FractionalChangeCollection',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', $headers, [
            'key' => 'count',
            'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', $headers, [
            'key' => 'label',
            'size' => 16,
            'required' => false,
        ]);
        $this->waitForAllAttributes($databaseId, $collectionId);

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['count' => 5, 'label' => 'meter'],
        ]);
        $this->assertSame(201, $document['headers']['status-code']);
        $url = $this->getRecordUrl($databaseId, $collectionId, $document['body']['$id']);

        $count = fn (): int => $this->client->call(Client::METHOD_GET, $url, $headers)['body']['count'];

        $increased = $this->client->call(Client::METHOD_PATCH, $url . '/count/increment', $headers, [
            'value' => 1.5,
        ]);
        $this->assertSame(200, $increased['headers']['status-code'], $increased['body']['message'] ?? '');
        $this->assertSame(7, $increased['body']['count'], 'an increment of 1.5 adds 2');
        $this->assertSame(7, $count());

        $decreased = $this->client->call(Client::METHOD_PATCH, $url . '/count/decrement', $headers, [
            'value' => 2.5,
        ]);
        $this->assertSame(200, $decreased['headers']['status-code'], $decreased['body']['message'] ?? '');
        $this->assertSame(4, $decreased['body']['count'], 'a decrement of 2.5 subtracts 3');
        $this->assertSame(4, $count());

        foreach (['increment' => 'max', 'decrement' => 'min'] as $method => $bound) {
            $unchanged = $this->client->call(Client::METHOD_PATCH, $url . '/count/' . $method, $headers, [
                'value' => 0.4,
            ]);
            $this->assertSame(200, $unchanged['headers']['status-code'], $unchanged['body']['message'] ?? '');
            $this->assertSame(4, $unchanged['body']['count'], "a {$method} of 0.4 changes nothing");

            $unbounded = $this->client->call(Client::METHOD_PATCH, $url . '/count/' . $method, $headers, [
                'value' => 0.4,
                $bound => $method === 'increment' ? 1 : 10,
            ]);
            $this->assertSame(200, $unbounded['headers']['status-code'], "a {$method} that changes nothing does not check its {$bound}");
            $this->assertSame(4, $unbounded['body']['count']);
        }
        $this->assertSame(4, $count());

        $pastMax = $this->client->call(Client::METHOD_PATCH, $url . '/count/increment', $headers, [
            'value' => 1.5,
            'max' => 5.9,
        ]);
        $this->assertSame(400, $pastMax['headers']['status-code'], 'the rounded change is compared with the floored max');
        $this->assertSame(4, $count());

        $pastMin = $this->client->call(Client::METHOD_PATCH, $url . '/count/decrement', $headers, [
            'value' => 1.5,
            'min' => 2.1,
        ]);
        $this->assertSame(400, $pastMin['headers']['status-code'], 'the rounded change is compared with the ceiled min');
        $this->assertSame(4, $count());

        $ontoMin = $this->client->call(Client::METHOD_PATCH, $url . '/count/decrement', $headers, [
            'value' => 0.5,
            'min' => 2.1,
        ]);
        $this->assertSame(200, $ontoMin['headers']['status-code'], $ontoMin['body']['message'] ?? '');
        $this->assertSame(3, $ontoMin['body']['count'], 'a decrement of 0.5 subtracts 1 down to the ceiled min');
        $this->assertSame(3, $count());

        $zero = $this->client->call(Client::METHOD_PATCH, $url . '/count/increment', $headers, [
            'value' => 0,
        ]);
        $this->assertSame(400, $zero['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $zero['body']['type']);
        $this->assertSame('Value must be numeric and greater than 0', $zero['body']['message']);

        $text = $this->client->call(Client::METHOD_PATCH, $url . '/label/increment', $headers, [
            'value' => 1,
        ]);
        $this->assertSame(400, $text['headers']['status-code']);
        $this->assertSame('attribute_type_invalid', $text['body']['type']);
        $this->assertStringEndsWith('"label" is not a number', $text['body']['message']);
    }

    public function testDecrementAttribute(): void
    {
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'CounterDatabase'
        ]);

        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'CounterCollection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collectionId = $collection['body']['$id'];

        // Add integer attribute only when supported; schemaless adapters can still
        // store the field without a predefined attribute.
        if ($this->getSupportForAttributes()) {
            $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'count',
                'required' => true,
            ]);

            $this->waitForAttribute($databaseId, $collectionId, 'count');
        }

        // Create document with initial count = 10
        $doc = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['count' => 10],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);

        $documentId = $doc['body']['$id'];

        // Decrement by default 1 (count = 10 -> 9)
        $dec = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));
        $this->assertEquals(200, $dec['headers']['status-code']);
        $this->assertEquals(9, $dec['body']['count']);
        $this->assertEquals($collectionId, $dec['body'][$this->getContainerIdResponseKey()]);
        $this->assertEquals($databaseId, $dec['body']['$databaseId']);

        $get = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(9, $get['body']['count']);

        // Decrement by custom value 3 (count 9 -> 6)
        $dec2 = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'value' => 3
        ]);
        $this->assertEquals(200, $dec2['headers']['status-code']);
        $this->assertEquals(6, $dec2['body']['count']);

        $get2 = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(6, $get2['body']['count']);

        // Test min limit exceeded
        $err = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), ['min' => 7]);
        $this->assertEquals(400, $err['headers']['status-code']);

        // Test min limit exceeded with custom value
        $err = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'value' => 3,
            'min' => 5,
        ]);
        $this->assertEquals(400, $err['headers']['status-code']);

        // Test min limit 0
        $err = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'value' => 10,
            'min' => 0,
        ]);
        $this->assertEquals(400, $err['headers']['status-code']);

        // Test type error on non-numeric attribute
        $typeErr = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . '/count/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), ['value' => 'not-a-number']);
        $this->assertEquals(400, $typeErr['headers']['status-code']);

        // Test decrement with value 0
        $inc3 = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId) . "/count/increment", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'value' => 0
        ]);
        $this->assertEquals(400, $inc3['headers']['status-code']);
    }

    public function testSpatialPointAttributes(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial Point Test Database'
        ]);

        $databaseId = $database['body']['$id'];

        // Create collection with spatial and non-spatial attributes
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Spatial Point Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collectionId = $collection['body']['$id'];

        // Create string attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        // Create point attribute - handle both 201 (created) and 200 (already exists)
        $response = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'location',
            'required' => true,
        ]);

        $this->assertEquals(202, $response['headers']['status-code']);

        $this->waitForAllAttributes($databaseId, $collectionId);

        // Test 1: Create document with point attribute
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Test Location',
                'location' => [40.7128, -74.0060] // New York coordinates
            ]
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals([40.7128, -74.0060], $response['body']['location']);
        $documentId = $response['body']['$id'];

        // Test 2: Read document with point attribute
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([40.7128, -74.0060], $response['body']['location']);

        // Test 3: Update document with new point coordinates
        $response = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'location' => [40.7589, -73.9851] // Times Square coordinates
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([40.7589, -73.9851], $response['body']['location']);

        // Test 4: Upsert document with point attribute
        $response = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . Id::unique(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Upserted Location',
                'location' => [34.0522, -80] // Los Angeles coordinates
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([34.0522, -80], $response['body']['location']);

        // Test 5: Create document without permissions (should fail)
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Unauthorized Location',
                'location' => [0, 0]
            ]
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialLineAttributes(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial Line Test Database'
        ]);

        $databaseId = $database['body']['$id'];

        // Create collection with spatial and non-spatial attributes
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Spatial Line Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collectionId = $collection['body']['$id'];

        // Create integer attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'distance',
            'required' => true,
        ]);

        // Create line attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/line', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'route',
            'required' => true,
        ]);

        $this->waitForAllAttributes($databaseId, $collectionId);

        // Test 1: Create document with line attribute
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'distance' => 100,
                'route' => [[40.7128, -74.0060], [40.7589, -73.9851]] // Line from Downtown to Times Square
            ]
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals([[40.7128, -74.0060], [40.7589, -73.9851]], $response['body']['route']);
        $documentId = $response['body']['$id'];

        // Test 2: Read document with line attribute
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([[40.7128, -74.0060], [40.7589, -73.9851]], $response['body']['route']);

        // Test 3: Update document with new line coordinates
        $response = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'route' => [[40.7128, -74.0060], [40.7589, -73.9851], [40.7505, -73.9934]] // Extended route
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([[40.7128, -74.0060], [40.7589, -73.9851], [40.7505, -73.9934]], $response['body']['route']);

        // Test 4: Upsert document with line attribute
        $response = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . Id::unique(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'distance' => 200,
                'route' => [[34.0522, -80], [34.0736, -90]] // LA route
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([[34.0522, -80], [34.0736, -90]], $response['body']['route']);

        // Test 5: Delete document
        $response = $this->client->call(Client::METHOD_DELETE, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        // Test 6: Verify document is deleted
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialPolygonAttributes(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial Polygon Test Database'
        ]);

        $databaseId = $database['body']['$id'];

        // Create collection with spatial and non-spatial attributes
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Spatial Polygon Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collectionId = $collection['body']['$id'];

        // Create boolean attribute
        $boolResponse = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/boolean', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'active',
            'required' => true,
        ]);

        $this->assertEquals(202, $boolResponse['headers']['status-code']);

        // Create polygon attribute
        $polyResponse = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'area',
            'required' => true,
        ]);

        $this->assertEquals(202, $polyResponse['headers']['status-code']);

        $this->waitForAllAttributes($databaseId, $collectionId);

        // Test 1: Create document with polygon attribute
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'active' => true,
                'area' => [[[40.7128, -74.0060], [40.7589, -74.0060], [40.7589, -73.9851], [40.7128, -73.9851], [40.7128, -74.0060]]] // Manhattan area
            ]
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals([[[40.7128, -74.0060], [40.7589, -74.0060], [40.7589, -73.9851], [40.7128, -73.9851], [40.7128, -74.0060]]], $response['body']['area']);
        $documentId = $response['body']['$id'];

        // Test 2: Read document with polygon attribute
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([[[40.7128, -74.0060], [40.7589, -74.0060], [40.7589, -73.9851], [40.7128, -73.9851], [40.7128, -74.0060]]], $response['body']['area']);

        // Test 3: Update document with new polygon coordinates
        $response = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'area' => [[[40.7128, -74.0060], [40.7589, -74.0060], [40.7589, -73.9851], [40.7128, -73.9851], [40.7505, -73.9934], [40.7128, -74.0060]]] // Extended area
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([[[40.7128, -74.0060], [40.7589, -74.0060], [40.7589, -73.9851], [40.7128, -73.9851], [40.7505, -73.9934], [40.7128, -74.0060]]], $response['body']['area']);

        // Test 4: Upsert document with polygon attribute
        $response = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId) . '/' . $this->getRecordResource() . '/' . Id::unique(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'active' => false,
                'area' => [[[34.0522, -80], [34.0736, -80], [34.0736, -90], [34.0522, -90], [34.0522, -80]]] // LA area
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([[[34.0522, -80], [34.0736, -80], [34.0736, -90], [34.0522, -90], [34.0522, -80]]], $response['body']['area']);

        // Test 5: Create document without required polygon attribute (should fail)
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'active' => true
                // Missing required 'area' attribute
            ]
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialAttributesMixedCollection(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Mixed Spatial Test Database'
        ]);

        $databaseId = $database['body']['$id'];

        // Create collection with multiple spatial and non-spatial attributes
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Mixed Spatial Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collectionId = $collection['body']['$id'];

        // Create multiple attributes
        $nameAttr = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);
        $this->assertEquals(202, $nameAttr['headers']['status-code']);

        $centerAttr = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'center',
            'required' => true,
        ]);
        $this->assertEquals(202, $centerAttr['headers']['status-code']);

        $boundaryAttr = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/line', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'boundary',
            'required' => false,
        ]);
        $this->assertEquals(202, $boundaryAttr['headers']['status-code']);

        $coverageAttr = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'coverage',
            'required' => true,
        ]);
        $this->assertEquals(202, $coverageAttr['headers']['status-code']);

        $this->waitForAllAttributes($databaseId, $collectionId);

        // Test 1: Create document with all spatial attributes
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Central Park',
                'center' => [40.7829, -73.9654],
                'boundary' => [[40.7649, -73.9814], [40.8009, -73.9494]],
                'coverage' => [[[40.7649, -73.9814], [40.8009, -73.9814], [40.8009, -73.9494], [40.7649, -73.9494], [40.7649, -73.9814]]]
            ]
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals([40.7829, -73.9654], $response['body']['center']);
        $this->assertEquals([[40.7649, -73.9814], [40.8009, -73.9494]], $response['body']['boundary']);
        $this->assertEquals([[[40.7649, -73.9814], [40.8009, -73.9814], [40.8009, -73.9494], [40.7649, -73.9494], [40.7649, -73.9814]]], $response['body']['coverage']);
        $documentId = $response['body']['$id'];

        // Test 2: Update document with new spatial data
        $response = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $collectionId, $documentId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'center' => [40.7505, -73.9934],
                'boundary' => [[40.7305, -74.0134], [40.7705, -73.9734]],
                'coverage' => [[[40.7305, -74.0134], [40.7705, -74.0134], [40.7705, -73.9734], [40.7305, -73.9734], [40.7305, -74.0134]]]
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([40.7505, -73.9934], $response['body']['center']);
        $this->assertEquals([[40.7305, -74.0134], [40.7705, -73.9734]], $response['body']['boundary']);
        $this->assertEquals([[[40.7305, -74.0134], [40.7705, -74.0134], [40.7705, -73.9734], [40.7305, -73.9734], [40.7305, -74.0134]]], $response['body']['coverage']);

        // Test 3: Create document with minimal required attributes
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Minimal Location',
                'center' => [0, 0],
                'coverage' => [[[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]]
            ]
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals([0, 0], $response['body']['center']);

        // Test 4: Test permission validation - create without user context
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Unauthorized Location',
                'center' => [0, 0],
                'coverage' => [[[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]]
            ]
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testUpdateSpatialAttributes(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Update Spatial Attributes Test Database'
        ]);

        $databaseId = $database['body']['$id'];

        // Create collection with spatial attributes
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Update Spatial Attributes Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $collectionId = $collection['body']['$id'];

        // Create string attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        // Create point attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'location',
            'required' => true,
        ]);

        // Create line attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/line', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'route',
            'required' => false,
        ]);

        // Create polygon attribute
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'area',
            'required' => true,
        ]);

        $this->waitForAllAttributes($databaseId, $collectionId);

        // Test 1: Update point attribute - change required status
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId) . '/point/location', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'required' => false,
            'default' => null,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(false, $response['body']['required']);

        // Test 2: Update line attribute - change required status and add default value
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId) . '/line/route', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'required' => false,
            'default' => [[0, 0], [1, 1]],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(false, $response['body']['required']);
        $this->assertEquals([[0, 0], [1, 1]], $response['body']['default']);

        // Test 3: Update polygon attribute - change key name
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId) . '/polygon/area', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'newKey' => 'coverage',
            'default' => null,
            'required' => false
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('coverage', $response['body']['key']);

        // Test 4: Update point attribute - add default value
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId) . '/point/location', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'default' => [0, 0],
            'required' => false
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([0, 0], $response['body']['default']);

        // Test 5: Verify attribute updates by creating a document
        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Test Location',
                'coverage' => [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]]
            ]
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals([0, 0], $response['body']['location']); // Should use default value
        $this->assertEquals([[0, 0], [1, 1]], $response['body']['route']); // Should use default value

        // Test 6: Update point attribute without sending default - clears the stored default
        $response = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId) . '/point/location', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'required' => false
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Test Location',
                'location' => null
            ]
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNull($response['body']['location']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialQuery(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial Query Test Database'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $databaseId = $database['body']['$id'];

        // Create collection with spatial attributes
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Spatial Query Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
                Permission::delete(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        // Create string attribute
        $nameAttribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $nameAttribute['headers']['status-code']);

        // Create point attribute
        $pointAttribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'pointAttr',
            'required' => true,
        ]);

        $this->assertEquals(202, $pointAttribute['headers']['status-code']);

        // Create line attribute
        $lineAttribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/line', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'lineAttr',
            'required' => true,
        ]);

        $this->assertEquals(202, $lineAttribute['headers']['status-code']);

        // Create polygon attribute
        $polygonAttribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'polyAttr',
            'required' => true,
        ]);

        $this->assertEquals(202, $polygonAttribute['headers']['status-code']);

        // Wait for attributes to be created
        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create test documents with spatial data
        $documents = [
            [
                '$id' => 'doc1',
                'name' => 'Test Document 1',
                'pointAttr' => [6.0, 6.0],
                'lineAttr' => [[1.0, 1.0], [1.1,1.1] , [2.0, 2.0]],
                'polyAttr' => [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]]]
            ],
            [
                '$id' => 'doc2',
                'name' => 'Test Document 2',
                'pointAttr' => [7.0, 6.0],
                'lineAttr' => [[10.0, 10.0], [20.0, 20.0]],
                'polyAttr' => [[[20.0, 20.0], [30.0, 20.0], [30.0, 30.0], [20.0, 30.0], [20.0, 20.0]]]
            ],
            [
                '$id' => 'doc3',
                'name' => 'Test Document 3',
                'pointAttr' => [25.0, 25.0],
                'lineAttr' => [[25.0, 25.0], [35.0, 35.0]],
                'polyAttr' => [[[40.0, 40.0], [50.0, 40.0], [50.0, 50.0], [40.0, 50.0], [40.0, 40.0]]]
            ]
        ];

        foreach ($documents as $doc) {
            $response = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                $this->getRecordIdParam() => $doc['$id'],
                'data' => [
                    'name' => $doc['name'],
                    'pointAttr' => $doc['pointAttr'],
                    'lineAttr' => $doc['lineAttr'],
                    'polyAttr' => $doc['polyAttr']
                ]
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
        }

        // Test 1: Equality on non-spatial attribute (name)
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::equal('name', ['Test Document 1'])->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body'][$this->getRecordResource()]);
        $this->assertEquals('doc1', $response['body'][$this->getRecordResource()][0]['$id']);

        // Test 3: Polygon attribute queries
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::equal('polyAttr', [[[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]]]])->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body'][$this->getRecordResource()]);
        $this->assertEquals('doc1', $response['body'][$this->getRecordResource()][0]['$id']);

        // Test 4: Not equal queries
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::notEqual('pointAttr', [[6.0, 6.0]])->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body'][$this->getRecordResource()]);

        // Test 4.1: contains on line (point on line)
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::contains('lineAttr', [[1.1, 1.1]])->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body'][$this->getRecordResource()]);
        $this->assertEquals('doc1', $response['body'][$this->getRecordResource()][0]['$id']);


        // Test 4.2: notContains on polygon (point outside all polygons)
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::notContains('polyAttr', [[15.0, 15.0]])->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(3, $response['body']['total']);

        // Test 4.3: intersects on polygon (point inside doc1 polygon)
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::intersects('polyAttr', [5.0, 5.0])->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals('doc1', $response['body'][$this->getRecordResource()][0]['$id']);

        // Test 4.4: notIntersects on polygon (point outside all polygons)
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::notIntersects('polyAttr', [60.0, 60.0])->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(3, $response['body']['total']);

        // Test 4.5: overlaps on polygon (polygon overlapping doc1)
        $overlapPoly = [[[5.0, 5.0], [12.0, 5.0], [12.0, 12.0], [5.0, 12.0], [5.0, 5.0]]];
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::overlaps('polyAttr', $overlapPoly)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals('doc1', $response['body'][$this->getRecordResource()][0]['$id']);

        // Test 4.6: notOverlaps on polygon (polygon that overlaps none)
        $noOverlapPoly = [[[60.0, 60.0], [70.0, 60.0], [70.0, 70.0], [60.0, 70.0], [60.0, 60.0]]];
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::notOverlaps('polyAttr', $noOverlapPoly)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(3, $response['body']['total']);

        // Test 4.7: distance (equals) on point
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceEqual('pointAttr', [6.0, 6.0], 1.0)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals('doc2', $response['body'][$this->getRecordResource()][0]['$id']);

        // Test 4.8: notDistance (outside radius) on point
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceNotEqual('pointAttr', [6.0, 6.0], 1.0)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);

        // Test 4.9: distanceGreaterThan
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceGreaterThan('pointAttr', [6.0, 6.0], 5.0)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);

        // Test 4.10: distanceLessThan
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceLessThan('pointAttr', [6.0, 6.0], 0.5)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);

        // Test 4.11: crosses on line (query line crosses doc1 line)
        $crossLine = [[1.0, 2.0], [2.0, 1.0]];
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::crosses('lineAttr', $crossLine)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals('doc1', $response['body'][$this->getRecordResource()][0]['$id']);

        // Test 4.12: notCrosses on line (query line does not cross any stored lines)
        $nonCrossLine = [[0.0, 1.0], [0.0, 2.0]];
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::notCrosses('lineAttr', $nonCrossLine)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(3, $response['body']['total']);

        // Test 4.13: touches on polygon (query polygon touches doc1 polygon at corner)
        $touchPoly = [[[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0], [10.0, 10.0]]];
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::touches('polyAttr', $touchPoly)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
        $this->assertEquals('doc1', $response['body'][$this->getRecordResource()][0]['$id']);

        // Test 4.14: notTouches on polygon (polygon far away should not touch)
        $farPoly = [[[60.0, 60.0], [70.0, 60.0], [70.0, 70.0], [60.0, 70.0], [60.0, 60.0]]];
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::notTouches('polyAttr', $farPoly)->toString()]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(3, $response['body']['total']);

        // Test 5: Select specific attributes
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::select(['name', 'pointAttr'])->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(3, $response['body'][$this->getRecordResource()]);

        foreach ($response['body'][$this->getRecordResource()] as $doc) {
            $this->assertArrayHasKey('name', $doc);
            $this->assertArrayHasKey('pointAttr', $doc);
            $this->assertArrayNotHasKey('lineAttr', $doc);
            $this->assertArrayNotHasKey('polyAttr', $doc);
        }

        // Test 6: Order by name
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::orderAsc('name')->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(3, $response['body'][$this->getRecordResource()]);
        $this->assertEquals('Test Document 1', $response['body'][$this->getRecordResource()][0]['name']);
        $this->assertEquals('Test Document 2', $response['body'][$this->getRecordResource()][1]['name']);
        $this->assertEquals('Test Document 3', $response['body'][$this->getRecordResource()][2]['name']);

        // Test 7: Limit results
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::limit(2)->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body'][$this->getRecordResource()]);

        // Test 8: Offset results
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::offset(1)->toString(), Query::limit(2)->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body'][$this->getRecordResource()]);

        // Test 9: Complex query with multiple conditions
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['name', 'pointAttr'])->toString(),
                Query::orderAsc('name')->toString(),
                Query::limit(1)->toString()
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body'][$this->getRecordResource()]);
        $this->assertEquals('Test Document 1', $response['body'][$this->getRecordResource()][0]['name']);

        // Test 11: Query with no results
        $response = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::equal('name', ['Non-existent Document'])->toString()]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(0, $response['body'][$this->getRecordResource()]);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialRelationshipOneToOne(): void
    {
        if (!$this->getSupportForRelationships() || !$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial OneToOne Test DB'
        ]);

        $databaseId = $database['body']['$id'];

        $place = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Place',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $placeId = $place['body']['$id'];

        $location = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Location',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $locationId = $location['body']['$id'];

        // attributes
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $placeId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 255,
            'required' => true,
        ]);

        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $locationId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'coordinates',
            'required' => true,
        ]);

        $this->waitForAttribute($databaseId, $locationId, 'coordinates');

        // relationship: place.oneToOne -> location
        $relation = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $placeId) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $locationId,
            'type' => RelationshipType::OneToOne->value,
            'key' => 'location',
            'twoWay' => true,
            'twoWayKey' => 'place',
            'onDelete' => RelationshipDeleteAction::Cascade->value,
        ]);
        $this->assertEquals(202, $relation['headers']['status-code']);

        $this->waitForAttribute($databaseId, $placeId, 'location');

        // create doc with nested spatial related doc
        $doc = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $placeId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Museum',
                'location' => [
                    '$id' => Id::unique(),
                    'coordinates' => [40.7794, -73.9632],
                ],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $doc['headers']['status-code']);
        $this->assertEquals([40.7794, -73.9632], $doc['body']['location']['coordinates']);

        // fetch with select to ensure relationship shape
        $fetched = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $placeId) . '/' . $this->getRecordResource() . '/' . $doc['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['name', 'location.coordinates'])->toString()
            ]
        ]);
        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertEquals([40.7794, -73.9632], $fetched['body']['location']['coordinates']);

        // cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $placeId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $locationId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialRelationshipOneToMany(): void
    {
        if (!$this->getSupportForRelationships() || !$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial OneToMany Test DB'
        ]);
        $databaseId = $database['body']['$id'];

        $person = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Person',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $personId = $person['body']['$id'];

        $visit = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Visit',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $visitId = $visit['body']['$id'];

        // attributes
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $personId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'fullName',
            'size' => 255,
            'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $visitId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'point',
            'required' => true,
        ]);

        $this->waitForAttribute($databaseId, $visitId, 'point');

        // relationship person.oneToMany -> visit
        $rel = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $personId) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $visitId,
            'type' => RelationshipType::OneToMany->value,
            'key' => 'visits',
            'twoWay' => true,
            'twoWayKey' => 'person',
        ]);
        $this->assertEquals(202, $rel['headers']['status-code']);

        $this->waitForAttribute($databaseId, $personId, 'visits');

        $personDoc = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $personId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'person-spatial-1',
            'data' => [
                'fullName' => 'Alice',
                'visits' => [
                    [ '$id' => 'visit-1', 'point' => [40.7589, -73.9851] ],
                    [ '$id' => 'visit-2', 'point' => [40.7505, -73.9934] ],
                ],
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $personDoc['headers']['status-code']);
        $this->assertCount(2, $personDoc['body']['visits']);
        $this->assertEquals([40.7589, -73.9851], $personDoc['body']['visits'][0]['point']);

        $visitDoc = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $visitId) . '/' . $this->getRecordResource() . '/visit-2', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['point', 'person.$id'])->toString()
            ]
        ]);
        $this->assertEquals(200, $visitDoc['headers']['status-code']);
        $this->assertEquals('person-spatial-1', $visitDoc['body']['person']['$id']);

        // cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $personId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $visitId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialRelationshipManyToOne(): void
    {

        if (!$this->getSupportForRelationships() || !$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial ManyToOne Test DB'
        ]);
        $databaseId = $database['body']['$id'];

        $cities = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'City',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $citiesId = $cities['body']['$id'];

        $stores = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Store',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $storesId = $stores['body']['$id'];

        // attributes
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $citiesId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'area',
            'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $storesId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 255,
            'required' => true,
        ]);

        $this->waitForAttribute($databaseId, $storesId, 'name');

        // relationship stores.manyToOne -> cities
        $rel = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $storesId) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $citiesId,
            'type' => RelationshipType::ManyToOne->value,
            'key' => 'city',
            'twoWay' => true,
            'twoWayKey' => 'stores',
        ]);
        $this->assertEquals(202, $rel['headers']['status-code']);

        $this->waitForAttribute($databaseId, $storesId, 'city');

        $store = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $storesId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'store-1',
            'data' => [
                'name' => 'Main Store',
                'city' => [
                    '$id' => Id::unique(),
                    'area' => [[[40.7128, -74.0060], [40.7589, -74.0060], [40.7589, -73.9851], [40.7128, -73.9851], [40.7128, -74.0060]]]
                ],
            ]
        ]);
        $this->assertEquals(201, $store['headers']['status-code']);
        $this->assertEquals('Main Store', $store['body']['name']);
        $this->assertEquals([[[40.7128, -74.0060], [40.7589, -74.0060], [40.7589, -73.9851], [40.7128, -73.9851], [40.7128, -74.0060]]], $store['body']['city']['area']);

        $city = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $citiesId) . '/' . $this->getRecordResource() . '/' . $store['body']['city']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['stores.$id'])->toString()
            ]
        ]);
        $this->assertEquals(200, $city['headers']['status-code']);
        $this->assertEquals('store-1', $city['body']['stores'][0]['$id']);

        // cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $storesId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $citiesId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialRelationshipManyToMany(): void
    {
        if (!$this->getSupportForRelationships() || !$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial ManyToMany Test DB'
        ]);
        $databaseId = $database['body']['$id'];

        $drivers = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Drivers',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $driversId = $drivers['body']['$id'];

        $zones = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Zones',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $zonesId = $zones['body']['$id'];

        // attributes
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $driversId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'home',
            'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $zonesId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'area',
            'required' => true,
        ]);

        $this->waitForAttribute($databaseId, $zonesId, 'area');

        // relationship drivers.manyToMany <-> zones
        $rel = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $driversId) . '/relationship', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getRelatedIdParam() => $zonesId,
            'type' => RelationshipType::ManyToMany->value,
            'key' => 'zones',
            'twoWay' => true,
            'twoWayKey' => 'drivers',
        ]);
        $this->assertEquals(202, $rel['headers']['status-code']);

        $this->waitForAttribute($databaseId, $driversId, 'zones');

        // create driver with two zones containing spatial polygons
        $driver = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $driversId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'driver-1',
            'data' => [
                'home' => [40.7128, -74.0060],
                'zones' => [
                    [ '$id' => 'zone-1', 'area' => [[[0,0],[10,0],[10,10],[0,10],[0,0]]]],
                    [ '$id' => 'zone-2', 'area' => [[[20,20],[30,20],[30,30],[20,30],[20,20]]]],
                ],
            ]
        ]);
        $this->assertEquals(201, $driver['headers']['status-code']);
        $this->assertCount(2, $driver['body']['zones']);
        $this->assertEquals([40.7128, -74.0060], $driver['body']['home']);

        $zone = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $zonesId) . '/' . $this->getRecordResource() . '/zone-1', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['drivers.$id'])->toString()
            ]
        ]);
        $this->assertEquals(200, $zone['headers']['status-code']);
        $this->assertEquals('driver-1', $zone['body']['drivers'][0]['$id']);

        // cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $driversId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $zonesId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialIndex(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial Index Test DB'
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'SpatialIdx',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        // Create spatial attributes: one required, one optional
        $reqPoint = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'pRequired',
            'required' => true,
        ]);
        $this->assertEquals(202, $reqPoint['headers']['status-code']);

        $optPoint = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'pOptional',
            'required' => false,
        ]);
        $this->assertEquals(202, $optPoint['headers']['status-code']);

        // Ensure attributes are available
        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create index on required spatial attribute (should succeed)
        $okIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'idx_required_point',
            'type' => IndexType::Spatial->value,
            $this->getIndexAttributesParam() => ['pRequired'],
        ]);
        $this->assertEquals(202, $okIndex['headers']['status-code']);

        // Create index on optional spatial attribute (should fail for adapters that don't support spatial index null)
        $badIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'idx_optional_point',
            'type' => IndexType::Spatial->value,
            $this->getIndexAttributesParam() => ['pOptional'],
        ]);

        if ($this->getSupportForSpatialIndexNull()) {
            // PostgreSQL allows spatial indexes on nullable columns
            $this->assertEquals(202, $badIndex['headers']['status-code']);
        } else {
            // MariaDB requires spatial indexed columns to be NOT NULL
            $this->assertEquals(400, $badIndex['headers']['status-code']);

            // updating the attribute to required to create index
            $updated = $this->client->call(Client::METHOD_PATCH, $this->getSchemaUrl($databaseId, $collectionId, 'point', 'pOptional'), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'required' => true,
                'default' => null
            ]);
            $this->assertEquals(200, $updated['headers']['status-code']);

            $this->waitForAttribute($databaseId, $collectionId, 'pOptional');

            $retriedIndex = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'idx_optional_point',
                'type' => IndexType::Spatial->value,
                $this->getIndexAttributesParam() => ['pOptional'],
            ]);
            $this->assertEquals(202, $retriedIndex['headers']['status-code']);
        }

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialDistanceInMeter(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial Distance Meters Database'
        ]);

        $databaseId = $database['body']['$id'];

        // Create collection with spatial attribute
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Spatial Distance Meters Collection',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $collectionId = $collection['body']['$id'];

        // Create point attribute
        $response = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'loc',
            'required' => true,
        ]);

        $this->assertEquals(202, $response['headers']['status-code']);
        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create spatial index
        $indexResponse = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'idx_loc',
            'type' => IndexType::Spatial->value,
            $this->getIndexAttributesParam() => ['loc'],
        ]);

        $this->assertEquals(202, $indexResponse['headers']['status-code']);
        $this->waitForIndex($databaseId, $collectionId, 'idx_loc');


        // Two points roughly ~1000 meters apart by latitude delta (~0.009 deg ≈ 1km)
        $p0 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'p0',
            'data' => [
                'loc' => [0.0000, 0.0000]
            ]
        ]);

        $p1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => 'p1',
            'data' => [
                'loc' => [0.0090, 0.0000]
            ]
        ]);

        $this->assertEquals(201, $p0['headers']['status-code']);
        $this->assertEquals(201, $p1['headers']['status-code']);

        // distanceLessThan with meters=true: within 1500m should include both
        $within1_5km = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceLessThan('loc', [0.0000, 0.0000], 1500, true)->toString()]
        ]);

        $this->assertEquals(200, $within1_5km['headers']['status-code']);
        $this->assertCount(2, $within1_5km['body'][$this->getRecordResource()]);

        // Within 500m should include only p0 (exact point)
        $within500m = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceLessThan('loc', [0.0000, 0.0000], 500, true)->toString()]
        ]);

        $this->assertEquals(200, $within500m['headers']['status-code']);
        $this->assertCount(1, $within500m['body'][$this->getRecordResource()]);
        $this->assertEquals('p0', $within500m['body'][$this->getRecordResource()][0]['$id']);

        // distanceGreaterThan 500m should include only p1
        $greater500m = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceGreaterThan('loc', [0.0000, 0.0000], 500, true)->toString()]
        ]);

        $this->assertEquals(200, $greater500m['headers']['status-code']);
        $this->assertCount(1, $greater500m['body'][$this->getRecordResource()]);
        $this->assertEquals('p1', $greater500m['body'][$this->getRecordResource()][0]['$id']);

        // distanceEqual with 0m should return exact match p0
        $equalZero = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceEqual('loc', [0.0000, 0.0000], 0, true)->toString()]
        ]);

        $this->assertEquals(200, $equalZero['headers']['status-code']);
        $this->assertEquals('p0', $equalZero['body'][$this->getRecordResource()][0]['$id']);

        // distanceNotEqual with 0m should return p1
        $notEqualZero = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::distanceNotEqual('loc', [0.0000, 0.0000], 0, true)->toString()]
        ]);

        $this->assertEquals(200, $notEqualZero['headers']['status-code']);
        $this->assertEquals('p1', $notEqualZero['body'][$this->getRecordResource()][0]['$id']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->client->call(Client::METHOD_DELETE, $this->getDatabaseUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));
    }

    public function testSpatialColCreateOnExistingData(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial Distance Meters Database'
        ]);

        $databaseId = $database['body']['$id'];

        $colId = Id::unique();
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => $colId,
            'name' => 'spatial-test',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);

        $description = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'description',
            'size' => 512,
            'required' => false,
            'default' => '',
        ]);

        $this->assertEquals(202, $description['headers']['status-code']);
        $this->waitForAttribute($databaseId, $colId, 'description');

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $colId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'description' => 'description'
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);

        $point = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'loc',
            'required' => true,
        ]);

        if ($this->getSupportForSpatialIndexNull()) {
            $this->assertEquals(202, $point['headers']['status-code']);
        } else {
            $this->assertEquals(400, $point['headers']['status-code']);

            $point = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/point', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'loc',
                'required' => false,
                'default' => null
            ]);

            $this->assertEquals(202, $point['headers']['status-code']);
        }

        $line = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/line', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'route',
            'required' => true,
        ]);

        if ($this->getSupportForSpatialIndexNull()) {
            $this->assertEquals(202, $line['headers']['status-code']);
        } else {
            $this->assertEquals(400, $line['headers']['status-code']);

            $line = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/line', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'route',
                'required' => false,
                'default' => null
            ]);

            $this->assertEquals(202, $line['headers']['status-code']);
        }

        $poly = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'area',
            'required' => true,
        ]);

        if ($this->getSupportForSpatialIndexNull()) {
            $this->assertEquals(202, $poly['headers']['status-code']);
        } else {
            $this->assertEquals(400, $poly['headers']['status-code']);

            $poly = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/polygon', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]), [
                'key' => 'area',
                'required' => false,
                'default' => null
            ]);

            $this->assertEquals(202, $poly['headers']['status-code']);
        }
    }

    public function testSpatialColCreateOnExistingDataWithDefaults(): void
    {

        if (!$this->getSupportForSpatials()) {
            $this->expectNotToPerformAssertions();
            return;
        }
        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Spatial With Defaults Database'
        ]);

        $databaseId = $database['body']['$id'];

        $colId = Id::unique();
        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => $colId,
            'name' => 'spatial-test-defaults',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);

        $description = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'description',
            'size' => 512,
            'required' => false,
            'default' => '',
        ]);

        $this->assertEquals(202, $description['headers']['status-code']);
        $this->waitForAttribute($databaseId, $colId, 'description');

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $colId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'description' => 'description'
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);

        // Test point with default value
        $point = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/point', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'loc',
            'required' => false,
            'default' => [0.0, 0.0]
        ]);

        $this->assertEquals(202, $point['headers']['status-code']);

        // Test line with default value
        $line = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/line', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'route',
            'required' => false,
            'default' => [[0.0, 0.0], [1.0, 1.0]]
        ]);

        $this->assertEquals(202, $line['headers']['status-code']);

        // Test polygon with default value
        $poly = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $colId) . '/polygon', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'area',
            'required' => false,
            'default' => [[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]]]
        ]);

        $this->assertEquals(202, $poly['headers']['status-code']);

        // Wait for attributes to be available
        $this->waitForAllAttributes($databaseId, $colId);

        // Create a new document without spatial data to test default values
        $newDocument = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $colId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'description' => 'test default values'
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $newDocument['headers']['status-code']);

        $newDocumentId = $newDocument['body']['$id'];

        // Fetch the document to verify default values are applied
        $fetchedDocument = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $colId) . '/' . $this->getRecordResource() . '/' . $newDocumentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $fetchedDocument['headers']['status-code']);

        // Verify default values are applied
        $this->assertEquals([0.0, 0.0], $fetchedDocument['body']['loc']);
        $this->assertEquals([[0.0, 0.0], [1.0, 1.0]], $fetchedDocument['body']['route']);
        $this->assertEquals([[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]]], $fetchedDocument['body']['area']);
    }

    public function testNotContains(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'NotContains test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('NotContains test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $movies = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Movies',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $movies['headers']['status-code']);
        $this->assertEquals($movies['body']['name'], 'Movies');

        // Create Attributes (only when supported; DocumentsDB can still store fields schemalessly)
        if ($this->getSupportForAttributes()) {
            $title = $this->createAttribute($databaseId, $movies['body']['$id'], 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $title['headers']['status-code']);

            $genre = $this->createAttribute($databaseId, $movies['body']['$id'], 'string', [
                'key' => 'genre',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $genre['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $movies['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $movies['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Spider-Man: Homecoming',
                'genre' => 'Action',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $movies['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'The Avengers',
                'genre' => 'Action',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $movies['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Romantic Comedy',
                'genre' => 'Romance',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $row3['headers']['status-code']);

        // Test notContains query - should return movies that don't contain "Spider" in title
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $movies['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::select(['title', 'genre'])->toString(),
                    Query::notContains('title', ['Spider'])->toString(),
                    Query::limit(999)->toString(),
                    Query::offset(0)->toString()
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(2, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('The Avengers', $rows['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals('Romantic Comedy', $rows['body'][$this->getRecordResource()][1]['title']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testNotSearch(): void
    {
        $data = $this->setupFulltextSearchDocuments();
        $databaseId = $data['databaseId'];
        $booksId = $data['booksId'];

        // Test notSearch query - should return books that don't have "space" in the description
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $booksId),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey']
            ]),
            [
                'queries' => [
                    Query::notSearch('description', 'space')->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(2, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Romance Novel', $rows['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals('Mystery Thriller', $rows['body'][$this->getRecordResource()][1]['title']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testNotBetween(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'NotBetween test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('NotBetween test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $products = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Products',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $products['headers']['status-code']);
        $this->assertEquals($products['body']['name'], 'Products');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $name = $this->createAttribute($databaseId, $products['body']['$id'], 'string', [
                'key' => 'name',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $name['headers']['status-code']);

            $price = $this->createAttribute($databaseId, $products['body']['$id'], 'float', [
                'key' => 'price',
                'required' => true,
            ]);
            $this->assertEquals(202, $price['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $products['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $products['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Cheap Product',
                'price' => 5.99,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $products['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Mid Product',
                'price' => 25.00,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $products['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Expensive Product',
                'price' => 150.00,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $row3['headers']['status-code']);

        // Test notBetween query - should return products NOT priced between 10 and 50
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $products['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::notBetween('price', 10, 50)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(2, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Cheap Product', $rows['body'][$this->getRecordResource()][0]['name']);
        $this->assertEquals('Expensive Product', $rows['body'][$this->getRecordResource()][1]['name']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testNotStartsWith(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'NotStartsWith test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('NotStartsWith test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $employees = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Employees',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $employees['headers']['status-code']);
        $this->assertEquals($employees['body']['name'], 'Employees');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $name = $this->createAttribute($databaseId, $employees['body']['$id'], 'string', [
                'key' => 'name',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $name['headers']['status-code']);

            $department = $this->createAttribute($databaseId, $employees['body']['$id'], 'string', [
                'key' => 'department',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $department['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $employees['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $employees['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'John Smith',
                'department' => 'Engineering',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $employees['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Jane Doe',
                'department' => 'Marketing',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $employees['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Bob Johnson',
                'department' => 'Sales',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $row3['headers']['status-code']);

        // Test notStartsWith query - should return employees whose names don't start with "John"
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $employees['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::notStartsWith('name', 'John')->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(2, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Jane Doe', $rows['body'][$this->getRecordResource()][0]['name']);
        $this->assertEquals('Bob Johnson', $rows['body'][$this->getRecordResource()][1]['name']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testNotEndsWith(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'NotEndsWith test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('NotEndsWith test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $files = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Files',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $files['headers']['status-code']);
        $this->assertEquals($files['body']['name'], 'Files');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $filename = $this->createAttribute($databaseId, $files['body']['$id'], 'string', [
                'key' => 'filename',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $filename['headers']['status-code']);

            $type = $this->createAttribute($databaseId, $files['body']['$id'], 'string', [
                'key' => 'type',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $type['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $files['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $files['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'filename' => 'row.pdf',
                'type' => 'PDF',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $files['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'filename' => 'image.jpg',
                'type' => 'Image',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $files['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'filename' => 'presentation.pptx',
                'type' => 'Presentation',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $row3['headers']['status-code']);

        // Test notEndsWith query - should return files that don't end with ".pdf"
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $files['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::notEndsWith('filename', '.pdf')->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(2, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('image.jpg', $rows['body'][$this->getRecordResource()][0]['filename']);
        $this->assertEquals('presentation.pptx', $rows['body'][$this->getRecordResource()][1]['filename']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testCreatedBefore(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'CreatedBefore test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('CreatedBefore test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $posts = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Posts',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $posts['headers']['status-code']);
        $this->assertEquals($posts['body']['name'], 'Posts');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $title = $this->createAttribute($databaseId, $posts['body']['$id'], 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $title['headers']['status-code']);

            $content = $this->createAttribute($databaseId, $posts['body']['$id'], 'string', [
                'key' => 'content',
                'size' => 512,
                'required' => true,
            ]);
            $this->assertEquals(202, $content['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $posts['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $posts['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Old Post',
                'content' => 'This is an old post content',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        // Ensure different creation times
        usleep(500000);

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $posts['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Recent Post',
                'content' => 'This is a recent post content',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        // Get the creation time of the second post to use as boundary
        $secondPostCreatedAt = $row2['body']['$createdAt'];

        usleep(500000);

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $posts['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Newest Post',
                'content' => 'This is the newest post content',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $row3['headers']['status-code']);

        // Test createdBefore query - should return posts created before the second post
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $posts['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::createdBefore($secondPostCreatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(1, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Old Post', $rows['body'][$this->getRecordResource()][0]['title']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testCreatedAfter(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'CreatedAfter test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('CreatedAfter test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $events = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Events',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $events['headers']['status-code']);
        $this->assertEquals($events['body']['name'], 'Events');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $name = $this->createAttribute($databaseId, $events['body']['$id'], 'string', [
                'key' => 'name',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $name['headers']['status-code']);

            $description = $this->createAttribute($databaseId, $events['body']['$id'], 'string', [
                'key' => 'description',
                'size' => 512,
                'required' => true,
            ]);
            $this->assertEquals(202, $description['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $events['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $events['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Early Event',
                'description' => 'This is an early event',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        // Ensure different creation times
        usleep(500000);

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $events['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Middle Event',
                'description' => 'This is a middle event',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        // Get the creation time of the second event to use as boundary
        $secondEventCreatedAt = $row2['body']['$createdAt'];

        usleep(500000);

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $events['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Latest Event',
                'description' => 'This is the latest event',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(201, $row3['headers']['status-code']);

        // Test createdAfter query - should return events created after the second event
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $events['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::createdAfter($secondEventCreatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(1, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Latest Event', $rows['body'][$this->getRecordResource()][0]['name']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testCreatedBetween(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'CreatedBetween test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('CreatedBetween test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $articles = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Articles',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $articles['headers']['status-code']);
        $this->assertEquals($articles['body']['name'], 'Articles');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $title = $this->createAttribute($databaseId, $articles['body']['$id'], 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $title['headers']['status-code']);

            $content = $this->createAttribute($databaseId, $articles['body']['$id'], 'string', [
                'key' => 'content',
                'size' => 5000,
                'required' => true,
            ]);
            $this->assertEquals(202, $content['headers']['status-code']);

            // Wait for attributes to be available
            $this->waitForAllAttributes($databaseId, $articles['body']['$id']);
        }

        // Create first article
        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $articles['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'First Article',
                'content' => 'This is the first article content',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);
        $firstArticleCreatedAt = $row1['body']['$createdAt'];

        // Ensure different timestamps
        usleep(500000);

        // Create second article
        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $articles['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Second Article',
                'content' => 'This is the second article content',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);
        $secondArticleCreatedAt = $row2['body']['$createdAt'];

        usleep(500000);

        // Create third article
        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $articles['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Third Article',
                'content' => 'This is the third article content',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row3['headers']['status-code']);
        $thirdArticleCreatedAt = $row3['body']['$createdAt'];

        usleep(500000);

        // Create fourth article
        $row4 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $articles['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Fourth Article',
                'content' => 'This is the fourth article content',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row4['headers']['status-code']);

        // Test createdBetween query - should return articles created between first and third (inclusive)
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $articles['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::createdBetween($firstArticleCreatedAt, $thirdArticleCreatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(3, $rows['body'][$this->getRecordResource()]);

        // Verify the returned articles are the correct ones
        $titles = array_column($rows['body'][$this->getRecordResource()], 'title');
        $this->assertContains('First Article', $titles);
        $this->assertContains('Second Article', $titles);
        $this->assertContains('Third Article', $titles);
        $this->assertNotContains('Fourth Article', $titles);

        // Test createdBetween query - should return only the second article when using its timestamp for both bounds
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $articles['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::createdBetween($secondArticleCreatedAt, $secondArticleCreatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(1, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Second Article', $rows['body'][$this->getRecordResource()][0]['title']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testUpdatedBefore(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'UpdatedBefore test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('UpdatedBefore test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $tasks = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Tasks',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $tasks['headers']['status-code']);
        $this->assertEquals($tasks['body']['name'], 'Tasks');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $title = $this->createAttribute($databaseId, $tasks['body']['$id'], 'string', [
                'key' => 'title',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $title['headers']['status-code']);

            $status = $this->createAttribute($databaseId, $tasks['body']['$id'], 'string', [
                'key' => 'status',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $status['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $tasks['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $tasks['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Task One',
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);
        $taskOneId = $row1['body']['$id'];

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $tasks['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Task Two',
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);
        $taskTwoId = $row2['body']['$id'];

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $tasks['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'title' => 'Task Three',
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row3['headers']['status-code']);
        $taskThreeId = $row3['body']['$id'];

        // Update first task
        usleep(500000);
        $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $tasks['body']['$id']) . '/' . $this->getRecordResource() . '/' . $taskOneId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'status' => 'completed',
            ]
        ]);

        // Update second task and get its updated time
        usleep(500000);
        $updatedTaskTwo = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $tasks['body']['$id']) . '/' . $this->getRecordResource() . '/' . $taskTwoId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'status' => 'in_progress',
            ]
        ]);
        $secondTaskUpdatedAt = $updatedTaskTwo['body']['$updatedAt'];

        // Update third task
        usleep(500000);
        $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $tasks['body']['$id']) . '/' . $this->getRecordResource() . '/' . $taskThreeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'status' => 'review',
            ]
        ]);

        // Test updatedBefore query - should return tasks updated before the second task's update time
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $tasks['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::updatedBefore($secondTaskUpdatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(1, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Task One', $rows['body'][$this->getRecordResource()][0]['title']);
        $this->assertEquals('completed', $rows['body'][$this->getRecordResource()][0]['status']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testUpdatedAfter(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'UpdatedAfter test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('UpdatedAfter test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $orders = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Orders',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $orders['headers']['status-code']);
        $this->assertEquals($orders['body']['name'], 'Orders');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $orderNumber = $this->createAttribute($databaseId, $orders['body']['$id'], 'string', [
                'key' => 'orderNumber',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $orderNumber['headers']['status-code']);

            $status = $this->createAttribute($databaseId, $orders['body']['$id'], 'string', [
                'key' => 'status',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $status['headers']['status-code']);

            // Wait for worker
            $this->waitForAllAttributes($databaseId, $orders['body']['$id']);
        }

        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $orders['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'orderNumber' => 'ORD-001',
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);
        $orderOneId = $row1['body']['$id'];

        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $orders['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'orderNumber' => 'ORD-002',
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);
        $orderTwoId = $row2['body']['$id'];

        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $orders['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'orderNumber' => 'ORD-003',
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row3['headers']['status-code']);
        $orderThreeId = $row3['body']['$id'];

        // Update first order
        usleep(500000);
        $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $orders['body']['$id']) . '/' . $this->getRecordResource() . '/' . $orderOneId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'status' => 'processing',
            ]
        ]);

        // Update second order and get its updated time
        usleep(500000);
        $updatedOrderTwo = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $orders['body']['$id']) . '/' . $this->getRecordResource() . '/' . $orderTwoId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'status' => 'shipped',
            ]
        ]);
        $secondOrderUpdatedAt = $updatedOrderTwo['body']['$updatedAt'];

        // Update third order
        usleep(500000);
        $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $orders['body']['$id']) . '/' . $this->getRecordResource() . '/' . $orderThreeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'status' => 'delivered',
            ]
        ]);

        // Test updatedAfter query - should return orders updated after the second order's update time
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $orders['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::updatedAfter($secondOrderUpdatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(1, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('ORD-003', $rows['body'][$this->getRecordResource()][0]['orderNumber']);
        $this->assertEquals('delivered', $rows['body'][$this->getRecordResource()][0]['status']);
    }

    /**
     * @throws \Utopia\Database\Exception
     * @throws \Utopia\Database\Exception\Query
     */
    public function testUpdatedBetween(): void
    {
        // Create database
        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'UpdatedBetween test'
        ]);

        $this->assertNotEmpty($database['body']['$id']);
        $this->assertEquals(201, $database['headers']['status-code']);
        $this->assertEquals('UpdatedBetween test', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        // Create Collection
        $products = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Products',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $products['headers']['status-code']);
        $this->assertEquals($products['body']['name'], 'Products');

        // Create Attributes (only when supported)
        if ($this->getSupportForAttributes()) {
            $name = $this->createAttribute($databaseId, $products['body']['$id'], 'string', [
                'key' => 'name',
                'size' => 256,
                'required' => true,
            ]);
            $this->assertEquals(202, $name['headers']['status-code']);

            $price = $this->createAttribute($databaseId, $products['body']['$id'], 'float', [
                'key' => 'price',
                'required' => true,
            ]);
            $this->assertEquals(202, $price['headers']['status-code']);

            // Wait for attributes to be available
            $this->waitForAllAttributes($databaseId, $products['body']['$id']);
        }

        // Create first product
        $row1 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $products['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Product A',
                'price' => 99.99,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row1['headers']['status-code']);

        // Ensure different timestamps
        usleep(500000);

        // Create second product
        $row2 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $products['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Product B',
                'price' => 149.99,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row2['headers']['status-code']);

        usleep(500000);

        // Create third product
        $row3 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $products['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Product C',
                'price' => 199.99,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row3['headers']['status-code']);

        usleep(500000);

        // Create fourth product
        $row4 = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $products['body']['$id']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [
                'name' => 'Product D',
                'price' => 249.99,
            ],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
            ]
        ]);
        $this->assertEquals(201, $row4['headers']['status-code']);

        // Now update products in sequence to get different updatedAt timestamps
        usleep(500000);

        // Update first product
        $update1 = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $products['body']['$id']) . '/' . $this->getRecordResource() . '/' . $row1['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'price' => 89.99,
            ]
        ]);
        $this->assertEquals(200, $update1['headers']['status-code']);
        $firstProductUpdatedAt = $update1['body']['$updatedAt'];

        usleep(500000);

        // Update second product
        $update2 = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $products['body']['$id']) . '/' . $this->getRecordResource() . '/' . $row2['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'price' => 139.99,
            ]
        ]);
        $this->assertEquals(200, $update2['headers']['status-code']);
        $secondProductUpdatedAt = $update2['body']['$updatedAt'];

        usleep(500000);

        // Update third product
        $update3 = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $products['body']['$id']) . '/' . $this->getRecordResource() . '/' . $row3['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'price' => 189.99,
            ]
        ]);
        $this->assertEquals(200, $update3['headers']['status-code']);
        $thirdProductUpdatedAt = $update3['body']['$updatedAt'];

        usleep(500000);

        // Update fourth product
        $update4 = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $products['body']['$id']) . '/' . $this->getRecordResource() . '/' . $row4['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'price' => 239.99,
            ]
        ]);
        $this->assertEquals(200, $update4['headers']['status-code']);

        // Test updatedBetween query - should return products updated between first and third (inclusive)
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $products['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::updatedBetween($firstProductUpdatedAt, $thirdProductUpdatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(3, $rows['body'][$this->getRecordResource()]);

        // Verify the returned products are the correct ones
        $names = array_column($rows['body'][$this->getRecordResource()], 'name');
        $this->assertContains('Product A', $names);
        $this->assertContains('Product B', $names);
        $this->assertContains('Product C', $names);
        $this->assertNotContains('Product D', $names);

        // Test updatedBetween query - should return only the second product when using its timestamp for both bounds
        $rows = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $products['body']['$id']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'queries' => [
                    Query::updatedBetween($secondProductUpdatedAt, $secondProductUpdatedAt)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $rows['headers']['status-code']);
        $this->assertCount(1, $rows['body'][$this->getRecordResource()]);
        $this->assertEquals('Product B', $rows['body'][$this->getRecordResource()][0]['name']);
        $this->assertEquals(139.99, $rows['body'][$this->getRecordResource()][0]['price']);
    }

    public function testAggregateCount(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::count('*', 'total')->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $this->assertIsInt($result['body'][$this->getRecordResource()][0]['total']);
        $this->assertGreaterThanOrEqual(3, $result['body'][$this->getRecordResource()][0]['total']);
    }

    public function testAggregateSum(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::sum('releaseYear', 'totalYears')->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $this->assertArrayHasKey('totalYears', $result['body'][$this->getRecordResource()][0]);
        $this->assertIsInt($result['body'][$this->getRecordResource()][0]['totalYears'], 'A sum over an integer attribute is an integer');
        $this->assertGreaterThan(0, $result['body'][$this->getRecordResource()][0]['totalYears']);
    }

    public function testAggregateAvg(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::avg('releaseYear', 'avgYear')->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $this->assertArrayHasKey('avgYear', $result['body'][$this->getRecordResource()][0]);
        $this->assertIsFloat($result['body'][$this->getRecordResource()][0]['avgYear']);
        $this->assertGreaterThan(1900, $result['body'][$this->getRecordResource()][0]['avgYear']);
    }

    public function testAggregateMinMax(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', $data['documentIds'])->toString(),
                Query::min('releaseYear', 'earliest')->toString(),
                Query::max('releaseYear', 'latest')->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $row = $result['body'][$this->getRecordResource()][0];
        $this->assertSame(1944, $row['earliest']);
        $this->assertSame(2019, $row['latest']);
    }

    public function testGroupBy(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::count('*', 'total')->toString(),
                Query::groupBy(['title'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $rows = $result['body'][$this->getRecordResource()];
        $this->assertGreaterThanOrEqual(3, count($rows));

        foreach ($rows as $row) {
            $this->assertArrayHasKey('title', $row);
            $this->assertArrayHasKey('total', $row);
            $this->assertIsInt($row['total']);
            $this->assertGreaterThanOrEqual(1, $row['total']);
        }
    }

    public function testGroupByWithHaving(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::count('*', 'total')->toString(),
                Query::groupBy(['releaseYear'])->toString(),
                Query::having([Query::greaterThanEqual('total', 1)])->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $rows = $result['body'][$this->getRecordResource()];
        $this->assertGreaterThanOrEqual(1, count($rows));

        foreach ($rows as $row) {
            $this->assertArrayHasKey('total', $row);
            $this->assertIsInt($row['total']);
            $this->assertGreaterThanOrEqual(1, $row['total']);
        }
    }

    public function testGroupByWithHavingOrOverAliases(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];
        $groups = fn (array $having): array => $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::sum('releaseYear', 'total')->toString(),
                Query::groupBy(['releaseYear'])->toString(),
                ...\array_map(static fn (Query $query): string => $query->toString(), $having),
            ],
        ]);

        $all = $groups([]);
        $this->assertSame(200, $all['headers']['status-code']);
        $totals = \array_column($all['body'][$this->getRecordResource()], 'total', 'releaseYear');
        $least = \min($totals);
        $most = \max($totals);

        $result = $groups([Query::having([Query::or([
            Query::greaterThanEqual('total', $most),
            Query::lessThanEqual('total', $least),
        ])])]);

        $this->assertSame(200, $result['headers']['status-code'], $result['body']['message'] ?? '');
        $expected = \array_keys(\array_filter($totals, static fn (int $total): bool => $total === $most || $total === $least));
        $this->assertLessThan(\count($totals), \count($expected), 'the fixture needs a group between the extremes for having to filter');
        $actual = \array_column($result['body'][$this->getRecordResource()], 'releaseYear');
        \sort($expected);
        \sort($actual);
        $this->assertSame($expected, $actual);
    }

    public function testDistinct(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['releaseYear'])->toString(),
                Query::distinct()->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $rows = $result['body'][$this->getRecordResource()];
        $years = array_column($rows, 'releaseYear');
        $this->assertSame(count($years), count(array_unique($years)));
    }

    public function testJoin(): void
    {
        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupOneToOneRelationship();
        $databaseId = $data['databaseId'];
        $personId = $data['personCollection'];
        $libraryId = $data['libraryCollection'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $personId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'queries' => [
                Query::select(['fullName'])->toString(),
                Query::join($libraryId, 'lib', [Query::on('library', '$id')])->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $rows = $result['body'][$this->getRecordResource()];
        $this->assertGreaterThanOrEqual(1, count($rows));
    }

    public function testLeftJoin(): void
    {
        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupOneToOneRelationship();
        $databaseId = $data['databaseId'];
        $personId = $data['personCollection'];
        $libraryId = $data['libraryCollection'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $personId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'queries' => [
                Query::select(['fullName'])->toString(),
                Query::leftJoin($libraryId, 'lib', [Query::on('library', '$id')])->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $rows = $result['body'][$this->getRecordResource()];
        $this->assertGreaterThanOrEqual(1, count($rows));
    }

    public function testJoinWithAggregation(): void
    {
        if (!$this->getSupportForJoins() || !$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support join or aggregation queries');
        }

        $data = $this->setupOneToManyRelationship();
        $databaseId = $data['databaseId'];
        $personId = $data['personCollection'];
        $libraryId = $data['libraryCollection'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $personId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'queries' => [
                Query::count('*', 'total')->toString(),
                Query::join($libraryId, 'lib', [Query::on('libraries', '$id')])->toString(),
                Query::groupBy(['fullName'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $rows = $result['body'][$this->getRecordResource()];
        $this->assertGreaterThanOrEqual(1, count($rows));

        foreach ($rows as $row) {
            $this->assertArrayHasKey('total', $row);
            $this->assertArrayHasKey('fullName', $row);
        }
    }

    public function testCountDistinct(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::countDistinct('releaseYear', 'uniqueYears')->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $row = $result['body'][$this->getRecordResource()][0];
        $this->assertArrayHasKey('uniqueYears', $row);
        $this->assertIsInt($row['uniqueYears']);
        $this->assertGreaterThanOrEqual(2, $row['uniqueYears']);
    }

    public function testAggregateWithFilter(): void
    {
        if (!$this->getSupportForAggregations()) {
            $this->markTestSkipped('Adapter does not support aggregation queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::greaterThan('releaseYear', 2000)->toString(),
                Query::count('*', 'total')->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $row = $result['body'][$this->getRecordResource()][0];
        $this->assertArrayHasKey('total', $row);
        $this->assertIsInt($row['total']);
        $this->assertGreaterThanOrEqual(2, $row['total']);
    }

    /**
     * Verify that a session user cannot join to a collection they have no read permission on.
     * The joined collection is created with API key (no user permissions).
     */
    public function testJoinDeniedWithoutCollectionPermission(): void
    {
        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        // Create source collection with user read permission
        $source = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'JoinSource',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);

        $this->assertEquals(201, $source['headers']['status-code']);
        $sourceId = $source['body']['$id'];

        // Create target collection WITHOUT user read permission
        $target = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'JoinTargetNoAccess',
            $this->getSecurityParam() => true,
            'permissions' => [],
        ]);

        $this->assertEquals(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        // Create string attributes on both
        $this->createAttribute($databaseId, $sourceId, 'string', ['key' => 'name', 'size' => 128, 'required' => false]);
        $this->createAttribute($databaseId, $sourceId, 'string', ['key' => 'targetRef', 'size' => 36, 'required' => false]);
        $this->createAttribute($databaseId, $targetId, 'string', ['key' => 'secret', 'size' => 128, 'required' => false]);

        $this->waitForAttribute($databaseId, $sourceId, 'name');
        $this->waitForAttribute($databaseId, $sourceId, 'targetRef');
        $this->waitForAttribute($databaseId, $targetId, 'secret');

        // Create documents with API key
        $targetDoc = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $targetId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['secret' => 'classified-data'],
        ]);
        $this->assertEquals(201, $targetDoc['headers']['status-code']);

        $sourceDoc = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $sourceId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['name' => 'Test', 'targetRef' => $targetDoc['body']['$id']],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $sourceDoc['headers']['status-code']);

        // Session user tries to join to the target collection they can't read
        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $sourceId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::join($targetId, 'target', [Query::on('targetRef', '$id')])->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        if ($this->getSide() === 'client') {
            // The target has document security, so it is joined like it is listed: only the rows
            // the caller holds read on pair, and the classified document is not one of them.
            $this->assertCount(0, $result['body'][$this->getRecordResource()]);
            $this->assertStringNotContainsString('classified-data', json_encode($result['body'] ?? []));
        } else {
            $this->assertCount(1, $result['body'][$this->getRecordResource()]);
        }
    }

    /**
     * Verify that document-level permissions are enforced on joined tables.
     * User should only see joined rows where they have document-level read.
     */
    public function testJoinRespectsDocumentPermissions(): void
    {
        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupDatabase();
        $databaseId = $data['databaseId'];

        // Two collections with document security. The user holds collection-level read on orders only,
        // so payments are joined the way the user lists them: by their document permissions.
        $orders = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Orders',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $orders['headers']['status-code']);
        $ordersId = $orders['body']['$id'];

        $payments = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Payments',
            $this->getSecurityParam() => true,
            'permissions' => [
                Permission::create(Role::users()),
            ],
        ]);
        $this->assertEquals(201, $payments['headers']['status-code']);
        $paymentsId = $payments['body']['$id'];

        // Create attributes
        $this->createAttribute($databaseId, $ordersId, 'string', ['key' => 'item', 'size' => 128, 'required' => false]);
        $this->createAttribute($databaseId, $paymentsId, 'string', ['key' => 'orderId', 'size' => 36, 'required' => false]);
        $this->createAttribute($databaseId, $paymentsId, 'integer', ['key' => 'amount', 'required' => false]);

        $this->waitForAttribute($databaseId, $ordersId, 'item');
        $this->waitForAttribute($databaseId, $paymentsId, 'orderId');
        $this->waitForAttribute($databaseId, $paymentsId, 'amount');

        // Create order document (user can read)
        $order = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $ordersId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['item' => 'Widget'],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $order['headers']['status-code']);

        // Create payment that user CAN read
        $visiblePayment = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $paymentsId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['orderId' => $order['body']['$id'], 'amount' => 100],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
            ],
        ]);
        $this->assertEquals(201, $visiblePayment['headers']['status-code']);

        // Create payment that user CANNOT read (only admin)
        $hiddenPayment = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $paymentsId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            $this->getRecordIdParam() => Id::unique(),
            'data' => ['orderId' => $order['body']['$id'], 'amount' => 9999],
            'permissions' => [
                Permission::read(Role::user('admin-only')),
            ],
        ]);
        $this->assertEquals(201, $hiddenPayment['headers']['status-code']);

        // Join orders with payments - user should only see the visible payment
        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $ordersId), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::join($paymentsId, 'pay', [Query::on('$id', 'orderId')])->toString(),
                Query::sum('amount', 'totalPaid')->toString(),
                Query::groupBy(['item'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $rows = $result['body'][$this->getRecordResource()];
        $this->assertCount(1, $rows);
        if ($this->getSide() === 'client') {
            $this->assertSame(100, $rows[0]['totalPaid']);
        } else {
            $this->assertSame(10099, $rows[0]['totalPaid']);
        }
    }

    /**
     * Verify that API key users can join across collections freely.
     */
    public function testJoinWithApiKeyBypassesDocumentPermissions(): void
    {
        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupOneToOneRelationship();
        $databaseId = $data['databaseId'];
        $personId = $data['personCollection'];
        $libraryId = $data['libraryCollection'];

        // API key has full access
        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $personId), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [
                Query::join($libraryId, 'lib', [Query::on('library', '$id')])->toString(),
                Query::count('*', 'total')->toString(),
            ],
        ]);

        $this->assertEquals(200, $result['headers']['status-code']);
        $this->assertNotEmpty($result['body'][$this->getRecordResource()]);
    }

    /**
     * Verify join to nonexistent collection fails gracefully.
     */
    public function testJoinToNonexistentCollection(): void
    {
        if (!$this->getSupportForJoins()) {
            $this->markTestSkipped('Adapter does not support join queries');
        }

        $data = $this->setupDocuments();
        $databaseId = $data['databaseId'];

        $result = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::join('nonexistent_collection', 'missing', [Query::on('title', '$id')])->toString(),
            ],
        ]);

        $this->assertGreaterThanOrEqual(400, $result['headers']['status-code']);
    }

    public function testDocumentWithEmptyPayload(): void
    {
        $data = $this->setupCollection();
        $databaseId = $data['databaseId'];
        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => [],
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);
        if ($this->getSupportForAttributes()) {
            $this->assertEquals(400, $document['headers']['status-code']);
        } else {
            $this->assertEquals(201, $document['headers']['status-code']);
            $this->assertEquals($data['moviesId'], $document['body'][$this->getContainerIdResponseKey()]);
            $this->assertArrayNotHasKey('$collection', $document['body']);
            $this->assertEquals($databaseId, $document['body']['$databaseId']);
            $this->assertTrue(array_key_exists('$sequence', $document['body']));
            $this->assertIsString($document['body']['$sequence']);

            $documentId = $document['body']['$id'];

            $fetched = $this->client->call(
                Client::METHOD_GET,
                $this->getRecordUrl($databaseId, $data['moviesId'], $documentId),
                array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders())
            );

            $this->assertEquals(200, $fetched['headers']['status-code']);
            $this->assertEqualsCanonicalizing([
                '$id',
                '$databaseId',
                '$createdAt',
                '$updatedAt',
                '$permissions',
                '$sequence',
                $this->getContainerIdResponseKey(),
            ], \array_keys($fetched['body']));
            $this->assertFalse(array_key_exists('$tenant', $fetched['body']));

            $updated = $this->client->call(
                Client::METHOD_PATCH,
                $this->getRecordUrl($databaseId, $data['moviesId'], $documentId),
                array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'data' => [
                        'status' => 'draft',
                    ],
                ]
            );

            $this->assertEquals(200, $updated['headers']['status-code']);
            $this->assertEquals('draft', $updated['body']['status']);

            $refetched = $this->client->call(
                Client::METHOD_GET,
                $this->getRecordUrl($databaseId, $data['moviesId'], $documentId),
                array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders())
            );

            $this->assertEquals(200, $refetched['headers']['status-code']);
            $this->assertEquals('draft', $refetched['body']['status']);
        }
    }

    /**
     * API keys may set $createdAt / $updatedAt; invalid strings must return 400, not 500.
     * Assertions are HTTP status codes only (no error body matching).
     */
    public function testInvalidDate(): void
    {
        $data = $this->setupAttributes();
        $databaseId = $data['databaseId'];
        $invalidDatetime = '1dfs:12:55+sdf:00';
        $validUpdatedAt = '2024-01-01T00:00:00Z';

        $apiKeyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $documentPayload = [
            'title' => 'Captain America',
            'releaseYear' => 1944,
            'actors' => [
                'Chris Evans',
                'Samuel Jackson',
            ],
        ];
        $permissions = [
            Permission::read(Role::user($this->getUser()['$id'])),
            Permission::update(Role::user($this->getUser()['$id'])),
            Permission::delete(Role::user($this->getUser()['$id'])),
        ];

        $invalidCreate = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), $apiKeyHeaders, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => \array_merge($documentPayload, ['$updatedAt' => $invalidDatetime]),
            'permissions' => $permissions,
        ]);
        $this->assertEquals(400, $invalidCreate['headers']['status-code']);

        $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $data['moviesId']), $apiKeyHeaders, [
            $this->getRecordIdParam() => Id::unique(),
            'data' => $documentPayload,
            'permissions' => $permissions,
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];
        $this->assertNotEmpty($documentId);

        $invalidPatch = $this->client->call(
            Client::METHOD_PATCH,
            $this->getRecordUrl($databaseId, $data['moviesId'], $documentId),
            $apiKeyHeaders,
            [
                'data' => [
                    '$updatedAt' => $invalidDatetime,
                ],
            ]
        );
        $this->assertEquals(400, $invalidPatch['headers']['status-code']);

        $updated = $this->client->call(
            Client::METHOD_PATCH,
            $this->getRecordUrl($databaseId, $data['moviesId'], $documentId),
            $apiKeyHeaders,
            [
                'data' => [
                    '$updatedAt' => $validUpdatedAt,
                ],
            ]
        );
        $this->assertEquals(200, $updated['headers']['status-code']);

        $refetched = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($databaseId, $data['moviesId'], $documentId),
            $apiKeyHeaders
        );
        $this->assertEquals(200, $refetched['headers']['status-code']);
    }

    public function testSoftDeleteAndRestoreCollection(): void
    {
        $apiKeyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), $apiKeyHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'Soft Delete DB',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        try {
            $collectionId = Id::unique();
            $otherId = Id::unique();

            $created = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $apiKeyHeaders, [
                $this->getContainerIdParam() => $collectionId,
                'name' => 'Soft Delete Items',
                'permissions' => [
                    Permission::read(Role::any()),
                    Permission::write(Role::any()),
                ],
            ]);
            $this->assertEquals(201, $created['headers']['status-code']);

            $other = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $apiKeyHeaders, [
                $this->getContainerIdParam() => $otherId,
                'name' => 'Surviving Items',
            ]);
            $this->assertEquals(201, $other['headers']['status-code']);

            if ($this->getSupportForAttributes()) {
                $attr = $this->createAttribute($databaseId, $collectionId, 'string', [
                    'key' => 'title',
                    'size' => 128,
                    'required' => false,
                ]);
                $this->assertEquals(202, $attr['headers']['status-code']);
                $this->waitForAttribute($databaseId, $collectionId, 'title');
            }

            $record = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $apiKeyHeaders, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Preserved',
                ],
            ]);
            $this->assertEquals(201, $record['headers']['status-code']);
            $recordId = $record['body']['$id'];

            $listBefore = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId), $apiKeyHeaders);
            $this->assertEquals(200, $listBefore['headers']['status-code']);
            $totalBefore = $listBefore['body']['total'];

            // Soft delete (default force=false) hides the container while retaining data during grace period.
            $softDeleted = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), $apiKeyHeaders);
            $this->assertEquals(204, $softDeleted['headers']['status-code']);

            $getAfterSoftDelete = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId), $apiKeyHeaders);
            $this->assertEquals(404, $getAfterSoftDelete['headers']['status-code']);

            $listAfterSoftDelete = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId), $apiKeyHeaders);
            $this->assertEquals(200, $listAfterSoftDelete['headers']['status-code']);
            $this->assertEquals($totalBefore - 1, $listAfterSoftDelete['body']['total']);
            $listedIds = \array_column($listAfterSoftDelete['body'][$this->getContainerResource()], '$id');
            $this->assertNotContains($collectionId, $listedIds);
            $this->assertContains($otherId, $listedIds);

            $cursorList = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId), $apiKeyHeaders, [
                'queries' => [Query::cursorAfter(new Document(['$id' => $collectionId]))->toString()],
            ]);
            $this->assertEquals(400, $cursorList['headers']['status-code']);

            $updateSoftDeleted = $this->client->call(Client::METHOD_PUT, $this->getContainerUrl($databaseId, $collectionId), $apiKeyHeaders, [
                'name' => 'Should Fail',
            ]);
            $this->assertEquals(404, $updateSoftDeleted['headers']['status-code']);

            $duplicateCreate = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $apiKeyHeaders, [
                $this->getContainerIdParam() => $collectionId,
                'name' => 'Duplicate Should Fail',
            ]);
            $this->assertEquals(409, $duplicateCreate['headers']['status-code']);

            $doubleSoftDelete = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), $apiKeyHeaders);
            $this->assertEquals(404, $doubleSoftDelete['headers']['status-code']);

            $getRecordAfterSoftDelete = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $recordId), $apiKeyHeaders);
            $this->assertEquals(404, $getRecordAfterSoftDelete['headers']['status-code']);

            $listIndexesAfterSoftDelete = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $collectionId), $apiKeyHeaders);
            $this->assertEquals(404, $listIndexesAfterSoftDelete['headers']['status-code']);

            if ($this->getSupportForAttributes()) {
                $listSchemaAfterSoftDelete = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $collectionId), $apiKeyHeaders);
                $this->assertEquals(404, $listSchemaAfterSoftDelete['headers']['status-code']);
            }

            // Restore via PATCH .../status within the grace period.
            $restored = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $collectionId) . '/status', $apiKeyHeaders);
            $this->assertEquals(200, $restored['headers']['status-code']);
            $this->assertEquals($collectionId, $restored['body']['$id']);

            $getRestored = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId), $apiKeyHeaders);
            $this->assertEquals(200, $getRestored['headers']['status-code']);

            $listRestored = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId), $apiKeyHeaders);
            $this->assertEquals(200, $listRestored['headers']['status-code']);
            $this->assertEquals($totalBefore, $listRestored['body']['total']);
            $this->assertContains($collectionId, \array_column($listRestored['body'][$this->getContainerResource()], '$id'));

            $getRestoredRecord = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $recordId), $apiKeyHeaders);
            $this->assertEquals(200, $getRestoredRecord['headers']['status-code']);
            $this->assertSame('Preserved', $getRestoredRecord['body']['title']);

            // Restoring an already active container is rejected as invalid state.
            $restoreActive = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $collectionId) . '/status', $apiKeyHeaders);
            $this->assertEquals(400, $restoreActive['headers']['status-code']);

            // Staging a transaction before soft-delete must fail on commit once soft-deleted.
            $transaction = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $apiKeyHeaders);
            $this->assertEquals(201, $transaction['headers']['status-code']);
            $transactionId = $transaction['body']['$id'];

            $stagedId = Id::unique();
            $staged = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $apiKeyHeaders, [
                $this->getRecordIdParam() => $stagedId,
                'data' => [
                    'title' => 'Should Not Commit',
                ],
                'transactionId' => $transactionId,
            ]);
            $this->assertEquals(201, $staged['headers']['status-code']);

            // Re-soft-delete then test commit rejection, restore, and force=true hard-delete.
            $resoftDeleted = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId), $apiKeyHeaders);
            $this->assertEquals(204, $resoftDeleted['headers']['status-code']);

            $commitSoftDeleted = $this->client->call(Client::METHOD_PATCH, $this->getTransactionUrl($transactionId), $apiKeyHeaders, [
                'commit' => true,
            ]);
            $this->assertEquals(404, $commitSoftDeleted['headers']['status-code']);

            $restoredAgain = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $collectionId) . '/status', $apiKeyHeaders);
            $this->assertEquals(200, $restoredAgain['headers']['status-code']);

            $stagedRecord = $this->client->call(Client::METHOD_GET, $this->getRecordUrl($databaseId, $collectionId, $stagedId), $apiKeyHeaders);
            $this->assertEquals(404, $stagedRecord['headers']['status-code']);

            $forceDeleted = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $collectionId) . '?force=true', $apiKeyHeaders);
            $this->assertEquals(204, $forceDeleted['headers']['status-code']);

            $getForceDeleted = $this->client->call(Client::METHOD_GET, $this->getContainerUrl($databaseId, $collectionId), $apiKeyHeaders);
            $this->assertEquals(404, $getForceDeleted['headers']['status-code']);

            $restoreForceDeleted = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $collectionId) . '/status', $apiKeyHeaders);
            $this->assertEquals(404, $restoreForceDeleted['headers']['status-code']);

            $cleanupOther = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $otherId) . '?force=true', $apiKeyHeaders);
            $this->assertEquals(204, $cleanupOther['headers']['status-code']);
        } finally {
            $this->client->call(Client::METHOD_DELETE, $this->getApiBasePath() . '/' . $databaseId, $apiKeyHeaders);
        }
    }

    public function testSoftDeleteBlocksRelationshipLinksAndTransactions(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $apiKeyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), $apiKeyHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'Soft Delete Relationships DB',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        try {
            $authorsId = Id::unique();
            $booksId = Id::unique();

            $authors = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $apiKeyHeaders, [
                $this->getContainerIdParam() => $authorsId,
                'name' => 'Authors',
            ]);
            $this->assertEquals(201, $authors['headers']['status-code']);

            $books = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $apiKeyHeaders, [
                $this->getContainerIdParam() => $booksId,
                'name' => 'Books',
            ]);
            $this->assertEquals(201, $books['headers']['status-code']);

            $nameAttr = $this->createAttribute($databaseId, $authorsId, 'string', [
                'key' => 'name',
                'size' => 128,
                'required' => false,
            ]);
            $this->assertEquals(202, $nameAttr['headers']['status-code']);
            $this->waitForAttribute($databaseId, $authorsId, 'name');

            $titleAttr = $this->createAttribute($databaseId, $booksId, 'string', [
                'key' => 'title',
                'size' => 128,
                'required' => false,
            ]);
            $this->assertEquals(202, $titleAttr['headers']['status-code']);
            $this->waitForAttribute($databaseId, $booksId, 'title');

            $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $booksId, 'relationship'), $apiKeyHeaders, [
                $this->getRelatedIdParam() => $authorsId,
                'type' => RelationshipType::OneToOne->value,
                'key' => 'author',
                'twoWay' => false,
            ]);
            $this->assertEquals(202, $relationship['headers']['status-code']);
            $this->waitForAttribute($databaseId, $booksId, 'author');

            $authorRecordId = Id::unique();
            $authorRecord = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $authorsId), $apiKeyHeaders, [
                $this->getRecordIdParam() => $authorRecordId,
                'data' => ['name' => 'Ada'],
            ]);
            $this->assertEquals(201, $authorRecord['headers']['status-code']);

            $bookRecordId = Id::unique();
            $bookRecord = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $booksId), $apiKeyHeaders, [
                $this->getRecordIdParam() => $bookRecordId,
                'data' => ['title' => 'Initial Book'],
            ]);
            $this->assertEquals(201, $bookRecord['headers']['status-code']);

            // Stage two transactions before soft-deleting the related collection.
            $txLink = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $apiKeyHeaders);
            $this->assertEquals(201, $txLink['headers']['status-code']);
            $txLinkId = $txLink['body']['$id'];

            $stageLink = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl($txLinkId) . '/operations', $apiKeyHeaders, [
                'operations' => [[
                    'action' => 'create',
                    'databaseId' => $databaseId,
                    $this->getContainerIdParam() => $booksId,
                    $this->getRecordIdParam() => Id::unique(),
                    'data' => [
                        'title' => 'Tx Link Book',
                        'author' => $authorRecordId,
                    ],
                ]],
            ]);
            $this->assertEquals(201, $stageLink['headers']['status-code']);

            $txNested = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $apiKeyHeaders);
            $this->assertEquals(201, $txNested['headers']['status-code']);
            $txNestedId = $txNested['body']['$id'];

            $stageNested = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl($txNestedId) . '/operations', $apiKeyHeaders, [
                'operations' => [[
                    'action' => 'create',
                    'databaseId' => $databaseId,
                    $this->getContainerIdParam() => $booksId,
                    $this->getRecordIdParam() => Id::unique(),
                    'data' => [
                        'title' => 'Tx Nested Book',
                        'author' => ['name' => 'Tx Nested Author'],
                    ],
                ]],
            ]);
            $this->assertEquals(201, $stageNested['headers']['status-code']);

            // Soft-delete Authors.
            $softDeleteAuthors = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $authorsId), $apiKeyHeaders);
            $this->assertEquals(204, $softDeleteAuthors['headers']['status-code']);

            // Direct writes referencing soft-deleted Authors by ID or nested object must be rejected.
            $createLinked = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $booksId), $apiKeyHeaders, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Linked Book',
                    'author' => $authorRecordId,
                ],
            ]);
            $this->assertEquals(404, $createLinked['headers']['status-code']);

            $createNested = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $booksId), $apiKeyHeaders, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Nested Book',
                    'author' => ['name' => 'Blocked Nested'],
                ],
            ]);
            $this->assertEquals(404, $createNested['headers']['status-code']);

            $updateLinked = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $booksId, $bookRecordId), $apiKeyHeaders, [
                'data' => [
                    'author' => $authorRecordId,
                ],
            ]);
            $this->assertEquals(404, $updateLinked['headers']['status-code']);

            $upsertLinked = $this->client->call(Client::METHOD_PUT, $this->getRecordUrl($databaseId, $booksId, $bookRecordId), $apiKeyHeaders, [
                'data' => [
                    'title' => 'Upserted Book',
                    'author' => $authorRecordId,
                ],
            ]);
            $this->assertEquals(404, $upsertLinked['headers']['status-code']);

            // Non-relationship updates on the active container still succeed.
            $updateTitle = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $booksId, $bookRecordId), $apiKeyHeaders, [
                'data' => [
                    'title' => 'Updated Title',
                ],
            ]);
            $this->assertEquals(200, $updateTitle['headers']['status-code']);

            // Staging via createOperations referencing soft-deleted Authors must be rejected.
            $txBlocked = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $apiKeyHeaders);
            $this->assertEquals(201, $txBlocked['headers']['status-code']);
            $txBlockedId = $txBlocked['body']['$id'];

            $stageBlockedLink = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl($txBlockedId) . '/operations', $apiKeyHeaders, [
                'operations' => [[
                    'action' => 'create',
                    'databaseId' => $databaseId,
                    $this->getContainerIdParam() => $booksId,
                    $this->getRecordIdParam() => Id::unique(),
                    'data' => [
                        'title' => 'Blocked Stage Link',
                        'author' => $authorRecordId,
                    ],
                ]],
            ]);
            $this->assertEquals(404, $stageBlockedLink['headers']['status-code']);

            $stageBlockedNested = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl($txBlockedId) . '/operations', $apiKeyHeaders, [
                'operations' => [[
                    'action' => 'create',
                    'databaseId' => $databaseId,
                    $this->getContainerIdParam() => $booksId,
                    $this->getRecordIdParam() => Id::unique(),
                    'data' => [
                        'title' => 'Blocked Stage Nested',
                        'author' => ['name' => 'Blocked Nested'],
                    ],
                ]],
            ]);
            $this->assertEquals(404, $stageBlockedNested['headers']['status-code']);

            // Committing previously staged operations targeting soft-deleted Authors must be rejected.
            $commitLink = $this->client->call(Client::METHOD_PATCH, $this->getTransactionUrl($txLinkId), $apiKeyHeaders, [
                'commit' => true,
            ]);
            $this->assertEquals(404, $commitLink['headers']['status-code']);

            $commitNested = $this->client->call(Client::METHOD_PATCH, $this->getTransactionUrl($txNestedId), $apiKeyHeaders, [
                'commit' => true,
            ]);
            $this->assertEquals(404, $commitNested['headers']['status-code']);

            // Restoring Authors restores relationship linking.
            $restored = $this->client->call(Client::METHOD_PATCH, $this->getContainerUrl($databaseId, $authorsId) . '/status', $apiKeyHeaders);
            $this->assertEquals(200, $restored['headers']['status-code']);

            $createAfterRestore = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $booksId), $apiKeyHeaders, [
                $this->getRecordIdParam() => Id::unique(),
                'data' => [
                    'title' => 'Restored Link Book',
                    'author' => $authorRecordId,
                ],
            ]);
            $this->assertEquals(201, $createAfterRestore['headers']['status-code']);
        } finally {
            $this->client->call(Client::METHOD_DELETE, $this->getApiBasePath() . '/' . $databaseId, $apiKeyHeaders);
        }
    }
}
