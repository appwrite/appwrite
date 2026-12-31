<?php

declare(strict_types=1);

namespace Tests\Unit\Databases;

use Appwrite\Database\Factory;
use Appwrite\Databases\EncryptedRows;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Attribute\Update;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Relationship;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;
use Utopia\Registry\Registry;

/**
 * Rows of a project's database, listed as the list endpoints do, with encrypted values of their own and in
 * the rows nested in them.
 */
final class EncryptedRowsTest extends TestCase
{
    private const string VAULTS = 'database_1_collection_1';

    private const string KEEPERS = 'database_1_collection_2';

    private const string VARIABLE = '_APP_OPENSSL_KEY_V3';

    private string|false $environment = false;

    private mixed $register = null;

    private Database $dbForPlatform;

    private Database $database;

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
        $cache = new Cache(new MemoryCache());
        $register = new Registry();
        $register->set('pools', fn () => $pools);
        $register->set('cache', fn () => $cache);
        $register->set('databaseFactory', fn () => fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new Factory($pools, $cache, $authorization));
        $GLOBALS['register'] = $register;

        $factory = new Factory($pools, $cache, new Authorization());
        $this->dbForPlatform = $factory->platform();
        $this->dbForPlatform->create();
        $schema = Config::getParam('collections', [])['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));

        $project = new Document(['$id' => 'vaults', '$sequence' => '7', 'database' => 'mysql://database_db_main', 'encryptionKeyVersion' => 1]);
        new Keys($this->dbForPlatform, new Env())->create($project, 1);

        $this->database = $factory->tenant(new Document(['$id' => 'main', 'database' => 'mysql://database_db_main']), $project);
        $this->database->create();
        $this->database->getAuthorization()->disable();
        $this->database->createCollection(Collection::create(id: self::VAULTS, attributes: [
            Attribute::string(key: 'title', size: 128),
            Attribute::string(key: 'secret', size: 1024, filters: ['encrypt']),
            Attribute::string(key: 'codes', size: 1024, array: true, filters: ['encrypt']),
            Attribute::datetime(key: 'opened'),
            Attribute::string(key: 'settings', size: 1024, filters: ['json']),
        ]));
        $this->database->createCollection(Collection::create(id: self::KEEPERS, attributes: [
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'pin', size: 1024, filters: ['encrypt']),
        ]));
        $this->database->createRelationship(self::VAULTS, Relationship::manyToOne(self::KEEPERS, key: 'keeper', twoWay: true, twoWayKey: 'vaults'));

        $this->database->createDocument(self::KEEPERS, new Document(['$id' => 'k1', 'name' => 'Ada', 'pin' => 'related plaintext']));
        foreach (['v1', 'v2'] as $id) {
            $this->database->createDocument(self::VAULTS, new Document([
                '$id' => $id,
                'title' => $id,
                'secret' => 'own plaintext',
                'codes' => ['first plaintext', 'second plaintext'],
                'opened' => '2024-02-01T00:00:00.000+00:00',
                // A customer's JSON that looks like a row
                'settings' => ['keeper' => ['$id' => 'k1', '$collection' => self::KEEPERS, 'pin' => 'not encrypted']],
                'keeper' => 'k1',
            ]));
        }
        $this->database->createDocument(self::VAULTS, new Document(['$id' => 'v3', 'title' => 'v3']));
    }

    protected function tearDown(): void
    {
        $GLOBALS['register'] = $this->register;
        \putenv($this->environment === false ? self::VARIABLE : self::VARIABLE . '=' . $this->environment);
    }

    /**
     * @param list<string> $select
     * @param int $envelopes how many encrypted values the rows hold as they are stored
     */
    #[DataProvider('selects')]
    public function testRowsAreReadAsStoredAndDecryptedLikeAPlainRead(array $select, int $envelopes): void
    {
        $queries = [Query::orderAsc('title'), ...($select === [] ? [] : [Query::select($select)])];
        $find = fn (): array => $select === []
            ? $this->database->skipRelationships(fn (): array => $this->database->find(self::VAULTS, $queries))
            : $this->database->find(self::VAULTS, $queries);
        $expected = $this->copies($find());

        $rows = $this->rows($select !== []);
        $this->assertTrue($rows->isCacheable());
        $documents = $rows->find($find);
        $stored = $this->copies($documents);
        $json = \json_encode($stored, JSON_THROW_ON_ERROR);
        $this->assertStringNotContainsString('plaintext', $json);
        $this->assertSame($envelopes, \substr_count($json, '\"key\":\"7:1\"'));

        $rows->decrypt($documents);
        $this->assertSame($expected, $this->copies($documents));

        // From the cache: copies, hydrated
        $cached = \array_map(static fn (array $row): Document => new Document($row), $stored);
        $rows->decrypt($cached);
        $this->assertSame($expected, $this->copies($cached));
    }

    /**
     * @return array<string, array{list<string>, int}>
     */
    public static function selects(): array
    {
        return [
            'every attribute' => [[], 6],
            'nested rows' => [['*', 'keeper.*'], 8],
            'one attribute' => [['title', 'codes'], 4],
            'one nested attribute' => [['title', 'keeper.pin'], 2],
            'no encrypted attribute' => [['title', 'keeper.name'], 0],
        ];
    }

    public function testRowsNestedTwoLevelsDeepAreDecrypted(): void
    {
        $queries = [Query::select(['*', 'vaults.*', 'vaults.keeper.*'])];
        $find = fn (): array => $this->database->find(self::KEEPERS, $queries);
        $expected = $this->copies($find());

        $rows = $this->rows(true, self::KEEPERS);
        $documents = $rows->find($find);
        $this->assertStringNotContainsString('plaintext', \json_encode($this->copies($documents), JSON_THROW_ON_ERROR));
        $rows->decrypt($documents);

        $this->assertSame($expected, $this->copies($documents));
    }

    public function testAProjectsOwnRowIsDecryptedWithItsKey(): void
    {
        $platform = $this->dbForPlatform;
        $platform->getAuthorization()->disable();
        $platform->createCollection(Collection::create(id: 'projects', attributes: [
            Attribute::integer(key: 'encryptionKeyVersion'),
            Attribute::string(key: 'secret', size: 1024, filters: ['encrypt']),
        ]));
        $project = $platform->createDocument('projects', new Document(['$id' => 'alpha', 'encryptionKeyVersion' => 1]));
        new Keys($platform, new Env())->create($project, 1);
        $platform->updateDocument('projects', 'alpha', new Document(['secret' => 'project plaintext']));

        $rows = EncryptedRows::of($platform, $platform->getCollection('projects'), 'projects', false);
        $this->assertInstanceOf(EncryptedRows::class, $rows);
        $documents = $rows->find(fn (): array => $platform->find('projects'));
        $stored = $this->copies($documents);
        $this->assertStringNotContainsString('plaintext', \json_encode($stored, JSON_THROW_ON_ERROR));
        $cached = \array_map(static fn (array $row): Document => new Document($row), $stored);

        foreach ([$documents, $cached] as $read) {
            $rows->decrypt($read);
            $this->assertSame('project plaintext', $read[0]->getAttribute('secret'));
        }
    }

    public function testAValueThatDoesNotDecryptFails(): void
    {
        $rows = $this->rows(false);
        $broken = \json_encode(['data' => 'AAAA', 'iv' => \str_repeat('0', 24), 'tag' => \str_repeat('0', 32), 'key' => '7:1']);

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('does not decrypt with project key 7:1');

        $rows->decrypt([new Document(['$id' => 'v1', 'secret' => $broken])]);
    }

    public function testTheSchemaChangesWithEveryCollectionTheRowsComeFrom(): void
    {
        $alone = $this->rows(false)->getSchema();
        $nested = $this->rows(true)->getSchema();
        $this->assertNotSame($alone, $nested);
        $this->assertSame($nested, $this->rows(true)->getSchema());

        $this->database->createAttribute(self::KEEPERS, Attribute::string(key: 'note', size: 1024));
        $noted = $this->rows(true)->getSchema();
        $this->assertNotSame($nested, $noted, 'A cached row does not have the new attribute');

        $this->database->createAttribute(self::KEEPERS, Attribute::string(key: 'phrase', size: 1024, filters: ['encrypt']));
        $encrypted = $this->rows(true)->getSchema();
        $this->assertNotSame($noted, $encrypted);
        $this->assertSame($alone, $this->rows(false)->getSchema(), 'A list without nested rows reads only its own collection');

        $this->database->deleteAttribute(self::KEEPERS, 'phrase');
        $this->assertSame($noted, $this->rows(true)->getSchema());
    }

    /**
     * The same schema and hash as crates/appwrite/databases/tests/encrypted_rows.rs: both runtimes name a cache field by it.
     */
    public function testTheSchemaIsTheOneRustComputes(): void
    {
        $this->assertSame(\md5('{"database_1_collection_1":[["secret","codes"],[["keeper","database_1_collection_2"]],["title","secret","codes","opened","settings","keeper"]],"database_1_collection_2":[["pin"],[["vaults","database_1_collection_1"]],["name","pin","vaults"]]}'), $this->rows(true)->getSchema());
        $this->assertSame(\md5('{"database_1_collection_1":[["secret","codes"],[["keeper","database_1_collection_2"]],["title","secret","codes","opened","settings","keeper"]]}'), $this->rows(false)->getSchema());
    }

    public function testACollectionWithoutEncryptedValuesNeedsNone(): void
    {
        $this->database->createCollection(Collection::create(id: 'plain', attributes: [Attribute::string(key: 'title', size: 128)]));

        $this->assertNull(EncryptedRows::of($this->database, $this->database->getCollection('plain'), 'plain', true));
    }

    public function testAnotherFilterOnAnEncryptedAttributeIsNotCacheable(): void
    {
        $this->database->updateAttribute(self::KEEPERS, 'pin', new Update(filters: ['json', 'encrypt']));

        $this->assertFalse($this->rows(true)->isCacheable());
        $this->assertTrue($this->rows(false)->isCacheable());
    }

    private function rows(bool $related, string $collection = self::VAULTS): EncryptedRows
    {
        $rows = EncryptedRows::of($this->database, $this->database->getCollection($collection), $collection, $related);
        $this->assertInstanceOf(EncryptedRows::class, $rows);

        return $rows;
    }

    /**
     * @param array<Document> $documents
     * @return list<array<string, mixed>>
     */
    private function copies(array $documents): array
    {
        return \array_values(\array_map(static fn (Document $document): array => $document->getArrayCopy(), $documents));
    }
}
