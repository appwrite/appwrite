<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Project;

use Appwrite\Database\Factory;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;
use Utopia\Registry\Registry;

/**
 * Reads values through the `encrypt` filter of a database built by the real
 * factory, the way a request reads them, with the project keys stored wrapped
 * in the platform database.
 */
final class CipherTest extends TestCase
{
    private const string FIXTURE = __DIR__ . '/../../../resources/encryption/project-key-vectors.json';

    private const string HOST = 'database_db_main';

    /** Encrypted attributes of every test collection, and the columns a platform row names its project with */
    private const array ENCRYPTED = ['secret', 'notes', 'credentials', 'httpPass', 'password'];

    private const array VARIABLES = ['_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V3', '_APP_OPENSSL_KEY_CURRENT', '_APP_DATABASE_SHARED_TABLES'];

    /** @var array<string, string|false> */
    private array $environment = [];

    private mixed $register = null;

    private Factory $factory;

    private Database $dbForPlatform;

    /** @var array<string, Database> */
    private array $databases = [];

    /** @var array<string, true> Test collections created so far, by database handle */
    private array $collections = [];

    protected function setUp(): void
    {
        // Migrations (V23 and others) replace the subquery filters for the process: read with the app's own
        require __DIR__ . '/../../../../app/init/database/filters.php';
        $fixture = self::fixture();

        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_CURRENT=1');
        \putenv('_APP_OPENSSL_KEY_V1=' . $fixture['legacy']['key']);
        \putenv('_APP_OPENSSL_KEY_V3=' . $fixture['masterKey']['value']);

        $pools = new Group();
        foreach (['console', self::HOST] as $name) {
            $connection = new ConnectedMemory();
            $pools->add(new Pool(new Stack(), $name, 1, static fn (): Adapter => $connection, 1.0));
        }
        $cache = new Cache(new MemoryCache());

        // The filter builds its platform database from the registry, as every process does
        $register = new Registry();
        $register->set('pools', fn () => $pools);
        $register->set('cache', fn () => $cache);
        $register->set('databaseFactory', fn () => fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new Factory($pools, $cache, $authorization));
        $this->register = $GLOBALS['register'] ?? null;
        $GLOBALS['register'] = $register;

        $this->factory = new Factory($pools, $cache, new Authorization());
        $this->dbForPlatform = $this->factory->platform();
        $this->dbForPlatform->create();

        // CE's own collections: an image that extends this config adds collections these tests never create
        $schema = (include __DIR__ . '/../../../../app/config/collections.php')['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $schema['attributes'],
            indexes: $schema['indexes'],
        ));

        foreach ($fixture['projectKeys'] as $row) {
            $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projectKeys', new Document([
                '$id' => $row['projectInternalId'] . '-' . $row['version'],
                'projectInternalId' => $row['projectInternalId'],
                'projectId' => 'project' . $row['projectInternalId'],
                'version' => $row['version'],
                'wrappedKey' => $row['wrappedKey'],
                'wrapper' => $row['wrapper'],
                'wrapperVersion' => $row['wrapperVersion'],
                'algorithm' => Cipher::METHOD,
                'status' => Keys::STATUS_ACTIVE,
                'retiredAt' => null,
            ])));
        }
    }

    protected function tearDown(): void
    {
        $GLOBALS['register'] = $this->register;

        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public static function vectors(): \Iterator
    {
        foreach (self::fixture()['vectors'] as $vector) {
            yield $vector['name'] => [$vector];
        }
    }

    /**
     * @param array<string, mixed> $vector
     */
    #[DataProvider('vectors')]
    public function testAValueEncryptedWithItsProjectKeyDecrypts(array $vector): void
    {
        $read = $this->storeAndRead($vector['projectInternalId'], $vector['collection'], $vector['attribute'], $vector['value'], $vector['id']);

        $this->assertSame($vector['plaintext'], $read);
    }

    public static function rejects(): \Iterator
    {
        foreach (self::fixture()['rejects'] as $reject) {
            yield $reject['name'] => [$reject];
        }
    }

    /**
     * A value read anywhere but the project, collection, attribute and row it was encrypted for, or altered, is an error.
     *
     * @param array<string, mixed> $reject
     */
    #[DataProvider('rejects')]
    public function testAValueThatDoesNotMatchWhereItIsStoredOrItsKeyIsAnError(array $reject): void
    {
        $this->assertReadFails($reject['projectInternalId'], $reject['collection'], $reject['attribute'], $reject['value'], $reject['id']);
    }

    public function testALegacyValueStillDecryptsWithTheServerKey(): void
    {
        $legacy = self::fixture()['legacy'];

        $this->assertSame($legacy['plaintext'], $this->storeAndRead('42', 'database_1_collection_2', 'secret', $legacy['value'], 'row1'));
        $this->assertSame($legacy['plaintext'], $this->storeAndRead('console', 'users', 'password', $legacy['value'], 'user1'));
    }

    public function testALegacyValueDecryptsWhereNoProjectCanBeFound(): void
    {
        $legacy = self::fixture()['legacy'];
        $database = $this->ownerlessDatabase();

        $this->assertSame($legacy['plaintext'], $this->readFrom($database, 'database_1_collection_2', 'secret', $legacy['value'], []));
    }

    public function testAProjectKeyValueWhereNoProjectCanBeFoundIsAnError(): void
    {
        $vector = self::fixture()['vectors'][0];
        $database = $this->ownerlessDatabase();

        $error = $this->readError($database, $vector['collection'], $vector['attribute'], $vector['value'], ['$id' => $vector['id']]);

        $this->assertStringContainsString('No owning project', $error->getMessage());
    }

    /**
     * A value naming a project key that fails is never retried with the server key,
     * even when its fields would open with that key as a legacy value.
     */
    public function testAFailedValueIsNeverDecryptedWithTheServerKey(): void
    {
        $legacy = self::fixture()['legacy'];
        $value = \json_decode($legacy['value'], true);
        $this->assertSame($legacy['plaintext'], $this->storeAndRead('42', 'database_1_collection_2', 'secret', \json_encode($value), 'row1'));

        $value['key'] = '42:1';

        $this->assertReadFails('42', 'database_1_collection_2', 'secret', \json_encode($value), 'row1');
    }

    /**
     * The key row decides the cipher: a value whose key row names one this server does not know is never
     * read, and the same value reads again once the row is back on the cipher it was written with.
     */
    public function testAValueWhoseKeyIsForAnUnknownAlgorithmIsAnError(): void
    {
        $vector = self::vector('secret of a user column');

        $this->setKeyAlgorithm('42-1', 'chacha20-poly1305');
        $this->assertReadFails('42', $vector['collection'], $vector['attribute'], $vector['value'], $vector['id']);

        $this->setKeyAlgorithm('42-1', Keys::ALGORITHM);
        $this->assertSame($vector['plaintext'], $this->storeAndRead('42', $vector['collection'], $vector['attribute'], $vector['value'], $vector['id']));
    }

    public function testAValueReadsWithTheKeyItsProjectHadWhenItWasWritten(): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));

        $first = $cipher->encrypt('written under version 1', '42', 'database_1_collection_2', 'secret', 'row1', 1);
        $second = $cipher->encrypt('written under version 2', '42', 'database_1_collection_2', 'secret', 'row2', 2);

        $this->assertSame('42:1', \json_decode($first, true)['key']);
        $this->assertSame('42:2', \json_decode($second, true)['key']);
        $this->assertSame('written under version 1', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $first, 'row1'));
        $this->assertSame('written under version 2', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $second, 'row2'));
    }

    /**
     * The longest platform secret, on MongoDB, where an internal id is a 36-character UUID.
     */
    public function testAnApiKeySecretFitsItsColumnWhenTheInternalIdIsAUuid(): void
    {
        $vector = self::vector('API key secret of a project with a 36-character internal id');
        $this->assertSame(36, \strlen($vector['projectInternalId']));
        $this->assertSame(\strlen('standard_') + 256, \strlen($vector['plaintext']));

        // CE's own collections: an image that extends this config adds collections these tests never create
        $columns = (include __DIR__ . '/../../../../app/config/collections.php')['console']['keys']['attributes'];
        $size = \array_values(\array_filter($columns, fn ($attribute) => $attribute->key === 'secret'))[0]->size;

        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $stored = $cipher->encrypt($vector['plaintext'], $vector['projectInternalId'], 'keys', 'secret', $vector['id'], 1);

        $this->assertLessThanOrEqual($size, \strlen($stored));
        $this->assertSame($vector['plaintext'], $this->storeAndRead($vector['projectInternalId'], 'keys', 'secret', $stored, $vector['id']));
    }

    public static function truncated(): \Iterator
    {
        yield 'no tag' => [['tag']];
        yield 'no iv' => [['iv']];
        yield 'no data' => [['data']];
        yield 'only the key' => [['data', 'iv', 'tag']];
    }

    /**
     * A value that names a project key but lost fields is an error: never read as plaintext,
     * and never opened with the server key.
     *
     * @param list<string> $missing
     */
    #[DataProvider('truncated')]
    public function testATruncatedValueIsAnError(array $missing): void
    {
        $vector = self::vector('secret of a user column');
        $value = \json_decode($vector['value'], true);
        $truncated = \array_diff_key($value, \array_flip($missing));
        [$database] = $this->storedRow('42', $vector['collection']);

        $error = $this->readError($database, $vector['collection'], $vector['attribute'], \json_encode($truncated), []);

        // The error never carries the stored value
        $this->assertStringNotContainsString($value['data'], $error->getMessage());
    }

    /**
     * A project-key value that does not decrypt fails the read of the project it is loaded with:
     * it is never dropped or left out.
     */
    public function testAProjectWithAValueThatDoesNotDecryptFailsToLoad(): void
    {
        // CE's own collections: an image that extends this config adds collections these tests never create
        $collections = (include __DIR__ . '/../../../../app/config/collections.php')['console'];
        foreach (['projects', 'platforms', 'webhooks', 'keys'] as $id) {
            $this->dbForPlatform->createCollection(Collection::create(id: $id, attributes: $collections[$id]['attributes'], indexes: $collections[$id]['indexes']));
        }
        $authorization = $this->dbForPlatform->getAuthorization();
        $authorization->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document(['$id' => 'project42', '$sequence' => '42', 'name' => 'Project', 'teamId' => 'team', 'teamInternalId' => '1', 'region' => 'default', 'database' => 'mysql://' . self::HOST])));
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $this->storeRaw('webhooks', 'good', ['projectInternalId' => '42', 'httpPass' => $cipher->encrypt('hook secret', '42', 'webhooks', 'httpPass', 'good', 1)]);
        $this->storeRaw('webhooks', 'copied', ['projectInternalId' => '42', 'httpPass' => $cipher->encrypt('copied', '43', 'webhooks', 'httpPass', 'copied', 1)]);
        $this->dbForPlatform->purgeCachedDocument('projects', 'project42');

        try {
            $project = $authorization->skip(fn () => $this->dbForPlatform->getDocument('projects', 'project42'));
        } catch (\RuntimeException $error) {
        }

        $this->assertInstanceOf(\RuntimeException::class, $error ?? null, 'A project loaded with a value that does not decrypt: ' . \var_export(isset($project) ? $project->getAttribute('webhooks') : null, true));
    }

    public static function copies(): \Iterator
    {
        yield 'another project' => ['43', 'database_1_collection_2', 'secret', 'row1'];
        yield 'another collection' => ['42', 'database_1_collection_3', 'secret', 'row1'];
        yield 'another attribute' => ['42', 'database_1_collection_2', 'notes', 'row1'];
        yield 'another row' => ['42', 'database_1_collection_2', 'secret', 'row2'];
    }

    #[DataProvider('copies')]
    public function testAnEncryptedValueCopiedToAnotherProjectCollectionAttributeOrRowIsAnError(string $projectInternalId, string $collection, string $attribute, string $id): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $value = $cipher->encrypt('copied value', '42', 'database_1_collection_2', 'secret', 'row1', 1);
        $this->assertSame('copied value', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $value, 'row1'));

        $this->assertReadFails($projectInternalId, $collection, $attribute, $value, $id);
    }

    /**
     * @return array<string, mixed>
     */
    private static function fixture(): array
    {
        return \json_decode((string) \file_get_contents(self::FIXTURE), true, flags: JSON_THROW_ON_ERROR);
    }

    /**
     * @return array<string, mixed>
     */
    private static function vector(string $name): array
    {
        return \array_values(\array_filter(self::fixture()['vectors'], fn (array $vector) => $vector['name'] === $name))[0];
    }

    /**
     * Store a raw value in a row as it would sit in the column, then read the row back.
     */
    private function storeAndRead(string $projectInternalId, string $collection, string $attribute, string $stored, string $id): mixed
    {
        [$database, $row] = $this->storedRow($projectInternalId, $collection);

        return $this->readFrom($database, $collection, $attribute, $stored, ['$id' => $id, ...$row]);
    }

    private function assertReadFails(string $projectInternalId, string $collection, string $attribute, string $stored, string $id): void
    {
        [$database, $row] = $this->storedRow($projectInternalId, $collection);

        $error = $this->readError($database, $collection, $attribute, $stored, ['$id' => $id, ...$row]);

        // The error never carries the stored value
        $this->assertStringNotContainsString(\json_decode($stored, true)['data'], $error->getMessage());
    }

    /**
     * The error a read throws. PHPUnit's own failures are RuntimeExceptions too, so the
     * read is the only call inside the try.
     *
     * @param array<string, mixed> $row
     */
    private function readError(Database $database, string $collection, string $attribute, string $stored, array $row): \RuntimeException
    {
        try {
            $read = $this->readFrom($database, $collection, $attribute, $stored, $row);
        } catch (\RuntimeException $error) {
            return $error;
        }

        $this->fail("A value was read from {$collection}.{$attribute}: " . \var_export($read, true));
    }

    /**
     * The database that holds a row of the collection, and what the row says about its project.
     *
     * @return array{Database, array<string, mixed>}
     */
    private function storedRow(string $projectInternalId, string $collection): array
    {
        return match ($collection) {
            'users' => [$this->dbForPlatform, []],
            'webhooks' => [$this->dbForPlatform, ['projectInternalId' => $projectInternalId]],
            'keys' => [$this->dbForPlatform, ['resourceType' => 'projects', 'resourceInternalId' => $projectInternalId]],
            default => [$this->projectDatabase($projectInternalId), []],
        };
    }

    /**
     * @param array<string, mixed> $row what the row says about its project, and its `$id` (a new one when it has none)
     */
    private function readFrom(Database $database, string $collection, string $attribute, string $stored, array $row): mixed
    {
        $authorization = $database->getAuthorization();

        $created = \spl_object_id($database) . '/' . $collection;

        if (!isset($this->collections[$created])) {
            $this->collections[$created] = true;
            $attributes = \array_map(fn (string $key) => Attribute::string(key: $key, size: 16384, filters: ['encrypt']), self::ENCRYPTED);
            foreach (['projectInternalId', 'resourceType', 'resourceInternalId'] as $key) {
                $attributes[] = Attribute::string(key: $key, size: 255);
            }
            $database->createCollection(Collection::create(id: $collection, attributes: $attributes));
        }

        // Written through the adapter: encode filters run even when skipped, and the column must hold exactly the stored value
        // A row read again under the same id is replaced: a value is bound to its row id
        $id = $row['$id'] ?? \uniqid();
        $now = DateTime::now();
        $database->getAdapter()->deleteDocument($database->getCollection($collection), $id);
        $database->getAdapter()->createDocument($database->getCollection($collection), new Document([
            '$permissions' => [],
            '$createdAt' => $now,
            '$updatedAt' => $now,
            $attribute => $stored,
            ...$row,
            '$id' => $id,
        ]));
        $database->purgeCachedDocument($collection, $id);

        return $authorization->skip(fn () => $database->getDocument($collection, $id))->getAttribute($attribute);
    }

    /**
     * Shared-table hosts, the platform's own pool among them, whose namespace is the platform's.
     */
    public static function sharedHosts(): \Iterator
    {
        yield 'another pool' => [self::HOST];
        yield 'the platform pool' => ['console'];
    }

    #[DataProvider('sharedHosts')]
    public function testASharedTableProjectInThePlatformNamespaceReadsItsKeyFromThePlatform(string $host): void
    {
        \putenv('_APP_DATABASE_SHARED_TABLES=' . $host);
        $database = $this->factory->project(new Document(['$id' => 'project42', '$sequence' => '42', 'database' => 'mysql://' . $host . '?namespace=_console']));
        $database->exists() || $database->create();
        $this->assertTrue($database->hasSharedTables());
        $this->assertSame($this->dbForPlatform->getNamespace(), $database->getNamespace());

        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $this->assertSame('tenant secret', $this->readFrom($database, 'documents', 'secret', $cipher->encrypt('tenant secret', '42', 'documents', 'secret', 'doc1', 1), ['$id' => 'doc1']));
    }

    #[DataProvider('sharedHosts')]
    public function testASharedTableProjectInThePlatformNamespaceWritesWithItsKeyFromThePlatform(string $host): void
    {
        \putenv('_APP_DATABASE_SHARED_TABLES=' . $host);
        $database = $this->factory->project(new Document(['$id' => 'project42', '$sequence' => '42', 'database' => 'mysql://' . $host . '?namespace=_console', 'encryptionKeyVersion' => 1]));
        $database->exists() || $database->create();
        $this->assertTrue($database->hasSharedTables());
        // Seals the key so it exists on the platform, outside the project's tenant
        new Cipher(new Keys($this->dbForPlatform, new Env()))->encrypt('seed', '42', 'documents', 'secret', 'seed', 1);
        $database->createCollection(Collection::create(id: 'writes', attributes: [Attribute::string(key: 'secret', size: 16384, filters: ['encrypt'])]));

        $written = $database->getAuthorization()->skip(fn () => $database->createDocument('writes', new Document(['$id' => 'one', 'secret' => 'tenant secret'])));

        $this->assertSame('tenant secret', $written->getAttribute('secret'));
        $this->assertSame('42:1', \json_decode((string) $database->getAuthorization()->skip(fn () => $database->skipFilters(fn () => $database->getDocument('writes', 'one'), ['encrypt']))->getAttribute('secret'), true)['key']);
    }

    /**
     * The platform pool holds one connection, so a second checkout while a write holds it times out.
     */
    public static function platformWrites(): \Iterator
    {
        yield 'locked read in a transaction' => [fn (Database $database) => $database->withTransaction(fn () => $database->getDocument('webhooks', 'hook', forUpdate: true))];
        yield 'update' => [fn (Database $database) => $database->updateDocument('webhooks', 'hook', new Document(['name' => 'Renamed']))];
    }

    /**
     * @param callable(Database): Document $write
     */
    #[DataProvider('platformWrites')]
    public function testAPlatformRowReadInsideAWriteOpensItsKeyOnTheWritesConnection(callable $write): void
    {
        $collections = (include __DIR__ . '/../../../../app/config/collections.php')['console'];
        foreach (['projects', 'webhooks'] as $id) {
            $this->dbForPlatform->createCollection(Collection::create(id: $id, attributes: $collections[$id]['attributes'], indexes: $collections[$id]['indexes']));
        }
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $this->storeRaw('projects', 'project42', ['$sequence' => '42', 'encryptionKeyVersion' => 1]);
        $this->storeRaw('webhooks', 'hook', ['projectInternalId' => '42', 'projectId' => 'project42', 'name' => 'Hook', 'httpPass' => $cipher->encrypt('hook secret', '42', 'webhooks', 'httpPass', 'hook', 1)]);
        // A cold key cache: the key row is read from the database
        $this->dbForPlatform->purgeCachedDocument('projectKeys', '42-1');

        $hook = $this->dbForPlatform->getAuthorization()->skip(fn () => $write($this->dbForPlatform));

        $this->assertSame('hook secret', $hook->getAttribute('httpPass'));
    }

    /**
     * A platform row encoded inside a transaction, on pool adapters that name no host as Cloud's do: telling the
     * platform handle apart and sealing with the key borrow no second connection from a pool of one.
     */
    public function testAPlatformRowEncodedInATransactionBorrowsNoSecondConnection(): void
    {
        $pools = new Group();
        foreach (['console', self::HOST] as $name) {
            $connection = new ConnectedMemory();
            $pools->add(new Pool(new Stack(), $name, 1, static fn (): Adapter => $connection, 0.0));
        }
        $cache = new Cache(new MemoryCache());
        $GLOBALS['register']->set('pools', fn () => $pools);
        $GLOBALS['register']->set('cache', fn () => $cache);
        $GLOBALS['register']->set('databaseFactory', fn () => fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new HostlessFactory($pools, $cache, $authorization));

        $platform = (new HostlessFactory($pools, $cache, new Authorization()))->platform();
        $platform->create();
        $collections = (static fn (): array => include __DIR__ . '/../../../../app/config/collections.php')()['console'];
        foreach (['projectKeys', 'projects', 'webhooks'] as $id) {
            $platform->createCollection(Collection::create(id: $id, attributes: $collections[$id]['attributes'], indexes: $collections[$id]['indexes']));
        }
        $platform->getAuthorization()->skip(fn () => $platform->createDocument('projectKeys', $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', '42-1'))));
        $now = DateTime::now();
        $platform->getAdapter()->createDocument($platform->getCollection('projects'), new Document(['$id' => 'project42', '$sequence' => '42', '$permissions' => [], '$createdAt' => $now, '$updatedAt' => $now, 'encryptionKeyVersion' => 1]));
        $webhooks = $platform->getCollection('webhooks');
        // A cold key cache: the key row is read from the database
        $platform->purgeCachedDocument('projectKeys', '42-1');

        $encoded = $platform->withTransaction(fn () => $platform->encode($webhooks, new Document(['$id' => 'hook', 'projectInternalId' => '42', 'projectId' => 'project42', 'name' => 'Hook', 'httpPass' => 'hook secret'])));

        $this->assertSame('42:1', \json_decode((string) $encoded->getAttribute('httpPass'), true)['key']);
    }

    /**
     * A platform row read inside a transaction, on pool adapters that name no host as Cloud's do: telling the
     * platform handle apart and opening the key borrow no second connection from a pool of one.
     */
    public function testAPlatformRowReadInATransactionBorrowsNoSecondConnection(): void
    {
        $pools = new Group();
        foreach (['console', self::HOST] as $name) {
            $connection = new ConnectedMemory();
            $pools->add(new Pool(new Stack(), $name, 1, static fn (): Adapter => $connection, 0.0));
        }
        $cache = new Cache(new MemoryCache());
        $GLOBALS['register']->set('pools', fn () => $pools);
        $GLOBALS['register']->set('cache', fn () => $cache);
        $GLOBALS['register']->set('databaseFactory', fn () => fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new HostlessFactory($pools, $cache, $authorization));

        $platform = (new HostlessFactory($pools, $cache, new Authorization()))->platform();
        $platform->create();
        $collections = (static fn (): array => include __DIR__ . '/../../../../app/config/collections.php')()['console'];
        foreach (['projectKeys', 'webhooks'] as $id) {
            $platform->createCollection(Collection::create(id: $id, attributes: $collections[$id]['attributes'], indexes: $collections[$id]['indexes']));
        }
        $platform->getAuthorization()->skip(fn () => $platform->createDocument('projectKeys', $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', '42-1'))));
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $now = DateTime::now();
        $platform->getAdapter()->createDocument($platform->getCollection('webhooks'), new Document([
            '$id' => 'hook',
            '$permissions' => [],
            '$createdAt' => $now,
            '$updatedAt' => $now,
            'projectInternalId' => '42',
            'projectId' => 'project42',
            'name' => 'Hook',
            'httpPass' => $cipher->encrypt('hook secret', '42', 'webhooks', 'httpPass', 'hook', 1),
        ]));
        // A cold key cache: the key row is read from the database
        $platform->purgeCachedDocument('projectKeys', '42-1');

        $hook = $platform->getAuthorization()->skip(fn () => $platform->withTransaction(fn () => $platform->getDocument('webhooks', 'hook', forUpdate: true)));

        $this->assertSame('hook secret', $hook->getAttribute('httpPass'));
    }

    /**
     * Write a platform row straight to storage, past the filters, as it would sit in the table.
     *
     * @param array<string, mixed> $attributes
     */
    private function storeRaw(string $collection, string $id, array $attributes): void
    {
        $now = DateTime::now();
        $this->dbForPlatform->getAdapter()->createDocument($this->dbForPlatform->getCollection($collection), new Document([
            '$id' => $id,
            '$permissions' => [],
            '$createdAt' => $now,
            '$updatedAt' => $now,
            ...$attributes,
        ]));
    }

    private function setKeyAlgorithm(string $id, string $algorithm): void
    {
        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projectKeys', $id, new Document(['algorithm' => $algorithm])));
        $this->dbForPlatform->purgeCachedDocument('projectKeys', $id);
    }

    private function projectDatabase(string $projectInternalId): Database
    {
        if (!isset($this->databases[$projectInternalId])) {
            $database = $this->factory->project(new Document([
                '$id' => 'project' . $projectInternalId,
                '$sequence' => $projectInternalId,
                'database' => 'mysql://' . self::HOST,
            ]));
            $database->create();
            $this->databases[$projectInternalId] = $database;
        }

        return $this->databases[$projectInternalId];
    }

    /**
     * A handle with no tenant and no project namespace, like a dedicated database's.
     */
    private function ownerlessDatabase(): Database
    {
        $database = (new Database(new ConnectedMemory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('')
            ->setAuthorization(new Authorization());
        $database->create();

        return $database;
    }
}

/**
 * Pool adapters that name no host, so asking one its host borrows a connection, as Cloud's factory builds them.
 */
final class HostlessFactory extends Factory
{
    #[\Override]
    protected function adapter(string $name): DatabasePool
    {
        return (new DatabasePool($this->pools->get($name)))->setDatabase($this->database);
    }
}
