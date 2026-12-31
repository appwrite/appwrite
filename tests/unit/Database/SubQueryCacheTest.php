<?php

declare(strict_types=1);

namespace Tests\Unit\Database;

use Appwrite\Database\Factory;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Platform\Modules\Videos\Base as Videos;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;
use Utopia\Registry\Registry;

/**
 * Every document a sub-query filter nests in another is cached with its encrypted values as stored, for every
 * collection in app/config/collections. crates/appwrite/core/tests/sub_query_cache.rs checks the same in Rust.
 */
final class SubQueryCacheTest extends TestCase
{
    private const string VARIABLE = '_APP_OPENSSL_KEY_V3';

    /** Stands for the internal ID of the document the filter runs for */
    private const string PARENT = '{parent}';

    /** The collection each filter reads, and what a row needs to be found by it */
    private const array READS = [
        'subQueryAccountKeys' => ['keys', ['resourceType' => 'users', 'resourceInternalId' => self::PARENT]],
        'subQueryAttributes' => ['attributes', ['collectionInternalId' => self::PARENT, 'databaseInternalId' => '1', 'type' => 'string']],
        'subQueryAuthenticators' => ['authenticators', ['userInternalId' => self::PARENT]],
        'subQueryCaptionSegments' => ['videosCaptionsSegments', ['captionInternalId' => self::PARENT]],
        'subQueryCaptions' => ['videosCaptions', ['videoInternalId' => self::PARENT]],
        'subQueryChallenges' => ['challenges', ['userInternalId' => self::PARENT]],
        'subQueryDeviceSessions' => ['sessions', ['deviceInternalId' => self::PARENT]],
        'subQueryIndexes' => ['indexes', ['collectionInternalId' => self::PARENT, 'databaseInternalId' => '1']],
        'subQueryKeys' => ['keys', ['resourceType' => 'projects', 'resourceInternalId' => self::PARENT]],
        'subQueryMemberships' => ['memberships', ['userInternalId' => self::PARENT]],
        'subQueryOrganizationKeys' => ['keys', ['resourceType' => 'teams', 'resourceInternalId' => self::PARENT]],
        'subQueryPlatforms' => ['platforms', ['projectInternalId' => self::PARENT, 'type' => 'web']],
        'subQueryProjectVariables' => ['variables', ['resourceType' => 'project']],
        'subQueryRenditionSegments' => ['videosRenditionsSegments', ['renditionInternalId' => self::PARENT]],
        'subQueryRenditions' => ['videosRenditions', ['videoInternalId' => self::PARENT, 'output' => Videos::OUTPUTS[0], 'status' => Videos::STATUS_READY]],
        'subQueryReportInsights' => ['insights', ['projectInternalId' => '1', 'reportInternalId' => self::PARENT]],
        'subQueryRuleRecords' => ['ruleRecords', ['ruleInternalId' => self::PARENT]],
        'subQuerySessions' => ['sessions', ['userInternalId' => self::PARENT]],
        'subQueryTargets' => ['targets', ['userInternalId' => self::PARENT]],
        'subQueryTokens' => ['tokens', ['userInternalId' => self::PARENT]],
        'subQueryTopicTargets' => ['targets', []],
        'subQueryVariables' => ['variables', ['resourceInternalId' => self::PARENT]],
        'subQueryWebhooks' => ['webhooks', ['projectInternalId' => self::PARENT]],
    ];

    private string|false $environment = false;

    private mixed $register = null;

    private MemoryCache $cache;

    private Factory $factory;

    private Database $dbForPlatform;

    protected function setUp(): void
    {
        $this->environment = \getenv(self::VARIABLE);
        \putenv(self::VARIABLE . '=' . \base64_encode(\random_bytes(32)));
        $this->register = $GLOBALS['register'] ?? null;

        $pools = new Group();
        foreach (['console', 'database_db_main'] as $name) {
            $connection = new SQLite(new \PDO('sqlite::memory:'));
            $pools->add(new Pool(new Stack(), $name, 1, static fn (): Adapter => $connection, 1.0));
        }
        $this->cache = new MemoryCache();
        $cache = new Cache($this->cache);
        $register = new Registry();
        $register->set('pools', fn () => $pools);
        $register->set('cache', fn () => $cache);
        $register->set('databaseFactory', fn () => fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new Factory($pools, $cache, $authorization));
        $GLOBALS['register'] = $register;

        $this->factory = new Factory($pools, $cache, new Authorization());
        $this->dbForPlatform = $this->factory->platform();
        $this->dbForPlatform->create();
        $this->dbForPlatform->getAuthorization()->disable();
        $this->create($this->dbForPlatform, 'projectKeys', self::collections()['console']['projectKeys']['attributes']);
        $this->key('console');
    }

    protected function tearDown(): void
    {
        $GLOBALS['register'] = $this->register;
        \putenv($this->environment === false ? self::VARIABLE : self::VARIABLE . '=' . $this->environment);
    }

    #[DataProvider('attributes')]
    public function testNestedDocumentsAreCachedWithEncryptedValuesAsStored(string $set, string $collection, string $key, string $filter): void
    {
        $this->assertArrayHasKey($filter, self::READS, "Add what {$filter} reads");
        [$related, $link] = self::READS[$filter];
        $database = $set === 'console' ? $this->dbForPlatform : $this->project();

        // First what the filter reads, and what the rows' own filters read: they also run for the documents created below
        $collections = self::collections();
        $schema = $collections[$set][$related] ?? $collections['projects'][$related];
        $this->create($database, $related, $schema['attributes']);
        foreach ($schema['attributes'] as $attribute) {
            foreach (\array_intersect_key(self::READS, \array_flip($attribute->filters)) as [$nested]) {
                $this->create($database, $nested, ($collections[$set][$nested] ?? $collections['projects'][$nested])['attributes']);
            }
        }
        if ($filter === 'subQueryTopicTargets') {
            $this->create($database, 'subscribers', $collections[$set]['subscribers']['attributes']);
        }

        // Only the attribute under test: the collection's other filters would read collections of their own
        $this->create($database, $collection, [
            Attribute::string(key: $key, size: 16384, filters: [$filter]),
            Attribute::string(key: 'databaseInternalId', size: 255),
            Attribute::string(key: 'projectInternalId', size: 255),
            Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
        ]);
        $parent = $database->createDocument($collection, new Document(['$id' => 'parent', 'databaseInternalId' => '1', 'projectInternalId' => '1', 'encryptionKeyVersion' => 1]));
        if ($collection === 'projects') {
            $this->key((string) $parent->getSequence());
        }

        $row = ['$id' => 'child', ...\array_map(fn (string $value): string => $value === self::PARENT ? (string) $parent->getSequence() : $value, $link)];
        if ($filter === 'subQueryVariables') {
            $row['resourceType'] = \substr($collection, 0, -1);
        }
        $encrypted = [];
        foreach ($schema['attributes'] as $attribute) {
            if (\in_array('encrypt', $attribute->filters, true)) {
                $value = \in_array('json', $attribute->filters, true) ? ['secret' => 'plaintext'] : 'plaintext';
                $encrypted[$attribute->key] = $attribute->array ? [$value] : $value;
            }
        }
        // The row's other required attributes do not matter here
        $child = $database->skipValidation(fn (): Document => $database->createDocument($related, new Document([...$row, ...$encrypted])));
        if ($filter === 'subQueryTopicTargets') {
            $database->skipValidation(fn (): Document => $database->createDocument('subscribers', new Document([
                '$id' => 'subscriber',
                'topicInternalId' => $parent->getSequence(),
                'targetInternalId' => $child->getSequence(),
            ])));
        }

        $database->purgeCachedDocument($collection, 'parent');
        $read = $database->getDocument($collection, 'parent');

        $nested = $read->getAttribute($key);
        $this->assertCount(1, $nested);
        $this->assertInstanceOf(Document::class, $nested[0]);
        $this->assertSame('child', $nested[0]->getId());
        $this->assertSame($related, $nested[0]->getCollection());
        foreach ($encrypted as $attribute => $value) {
            $this->assertSame($value, $nested[0]->getAttribute($attribute), $attribute);
        }

        [, $cacheKey] = $database->getCacheKeys($collection, 'parent');
        // The cache lowercases its keys
        $entry = \json_encode($this->cache->store[\strtolower($cacheKey)]['data'] ?? null, JSON_THROW_ON_ERROR);
        $this->assertStringContainsString('"child"', $entry, 'The document is cached with the rows nested in it');
        $this->assertStringNotContainsString('plaintext', $entry);
        $this->assertSame(\count($encrypted), \substr_count($entry, '\"iv\":'));

        $this->assertEquals($read->getArrayCopy(), $database->getDocument($collection, 'parent')->getArrayCopy());
    }

    /**
     * Every attribute with a sub-query filter, as [set, collection, attribute, filter].
     *
     * @return iterable<string, array{string, string, string, string}>
     */
    public static function attributes(): iterable
    {
        foreach (self::collections() as $set => $collections) {
            foreach ($collections as $id => $collection) {
                foreach ($collection['attributes'] ?? [] as $attribute) {
                    foreach ($attribute->filters as $filter) {
                        if (\str_starts_with($filter, 'subQuery')) {
                            yield "{$set} {$id}.{$attribute->key}" => [$set, $id, $attribute->key, $filter];
                        }
                    }
                }
            }
        }
    }

    /**
     * This repository's own collections: an edition that runs these tests loads its own into Config, with filters READS does not know.
     *
     * @return array<string, array<string, array<string, mixed>>>
     */
    private static function collections(): array
    {
        static $collections = null;

        return $collections ??= include __DIR__ . '/../../../app/config/collections.php';
    }

    private function project(): Database
    {
        $project = new Document(['$id' => 'project', '$sequence' => '7', 'database' => 'mysql://database_db_main', 'encryptionKeyVersion' => 1]);
        $this->key('7');
        $database = $this->factory->project($project);
        $database->create();

        return $database;
    }

    /**
     * Create the first key of the project with this internal ID.
     */
    private function key(string $sequence): void
    {
        new Keys($this->dbForPlatform, new Env())->create(new Document(['$id' => 'project' . $sequence, '$sequence' => $sequence]), 1);
    }

    /**
     * @param array<Attribute> $attributes
     */
    private function create(Database $database, string $id, array $attributes): void
    {
        $database->createCollection(Collection::create(id: $id, attributes: $attributes));
    }
}
