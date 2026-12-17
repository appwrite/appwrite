<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Project;

use Appwrite\Database\Factory;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Slot;
use Appwrite\Encryption\Wrapper\Env;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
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

    private const array VARIABLES = ['_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V3', '_APP_OPENSSL_KEY_CURRENT'];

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

        $schema = Config::getParam('collections', [])['console']['projectKeys'];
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
        $read = $this->storeAndRead($vector['projectInternalId'], $vector['collection'], $vector['attribute'], $vector['value']);

        $this->assertSame($vector['plaintext'], $read);
    }

    public static function rejects(): \Iterator
    {
        foreach (self::fixture()['rejects'] as $reject) {
            yield $reject['name'] => [$reject];
        }
    }

    /**
     * A value read anywhere but the slot it was encrypted for, or altered, is an error.
     *
     * @param array<string, mixed> $reject
     */
    #[DataProvider('rejects')]
    public function testAValueThatDoesNotMatchItsSlotOrKeyIsAnError(array $reject): void
    {
        $this->assertReadFails($reject['projectInternalId'], $reject['collection'], $reject['attribute'], $reject['value']);
    }

    public function testALegacyValueStillDecryptsWithTheServerKey(): void
    {
        $legacy = self::fixture()['legacy'];

        $this->assertSame($legacy['plaintext'], $this->storeAndRead('42', 'database_1_collection_2', 'secret', $legacy['value']));
        $this->assertSame($legacy['plaintext'], $this->storeAndRead('console', 'users', 'password', $legacy['value']));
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

        $error = $this->readError($database, $vector['collection'], $vector['attribute'], $vector['value'], []);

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
        $this->assertSame($legacy['plaintext'], $this->storeAndRead('42', 'database_1_collection_2', 'secret', \json_encode($value)));

        $value['key'] = '42:1';

        $this->assertReadFails('42', 'database_1_collection_2', 'secret', \json_encode($value));
    }

    /**
     * The key row decides the cipher: a value whose key row names one this server does not know is never
     * read, and the same value reads again once the row is back on the cipher it was written with.
     */
    public function testAValueWhoseKeyIsForAnUnknownAlgorithmIsAnError(): void
    {
        $vector = self::vector('secret of a user column');

        $this->setKeyAlgorithm('42-1', 'chacha20-poly1305');
        $this->assertReadFails('42', $vector['collection'], $vector['attribute'], $vector['value']);

        $this->setKeyAlgorithm('42-1', Keys::ALGORITHM);
        $this->assertSame($vector['plaintext'], $this->storeAndRead('42', $vector['collection'], $vector['attribute'], $vector['value']));
    }

    public function testAValueReadsWithTheKeyItsProjectHadWhenItWasWritten(): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $slot = new Slot('42', 'database_1_collection_2', 'secret');

        $first = $cipher->encrypt('written under version 1', $slot, 1);
        $second = $cipher->encrypt('written under version 2', $slot, 2);

        $this->assertSame('42:1', \json_decode($first, true)['key']);
        $this->assertSame('42:2', \json_decode($second, true)['key']);
        $this->assertSame('written under version 1', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $first));
        $this->assertSame('written under version 2', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $second));
    }

    public function testEncryptWritesTheFieldsOfTheFixtureFormat(): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $fixture = \json_decode(self::fixture()['vectors'][0]['value'], true);

        $first = \json_decode($cipher->encrypt('same plaintext', new Slot('42', 'database_1_collection_2', 'secret'), 1), true);
        $second = \json_decode($cipher->encrypt('same plaintext', new Slot('42', 'database_1_collection_2', 'secret'), 1), true);

        $this->assertSame(['data', 'iv', 'tag', 'key'], \array_keys($fixture));
        $this->assertSame(\array_keys($fixture), \array_keys($first));
        $this->assertSame(24, \strlen($first['iv']));
        $this->assertSame(32, \strlen($first['tag']));
        $this->assertNotSame($first['iv'], $second['iv'], 'Every value gets its own IV');
        $this->assertNotSame($first['data'], $second['data']);
    }

    /**
     * The longest platform secret, on MongoDB, where an internal id is a 36-character UUID.
     */
    public function testAnApiKeySecretFitsItsColumnWhenTheInternalIdIsAUuid(): void
    {
        $vector = self::vector('API key secret of a project with a 36-character internal id');
        $this->assertSame(36, \strlen($vector['projectInternalId']));
        $this->assertSame(\strlen('standard_') + 256, \strlen($vector['plaintext']));

        $columns = Config::getParam('collections', [])['console']['keys']['attributes'];
        $size = \array_values(\array_filter($columns, fn ($attribute) => $attribute->key === 'secret'))[0]->size;

        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $stored = $cipher->encrypt($vector['plaintext'], new Slot($vector['projectInternalId'], 'keys', 'secret'), 1);

        $this->assertLessThanOrEqual($size, \strlen($stored));
        $this->assertSame($vector['plaintext'], $this->storeAndRead($vector['projectInternalId'], 'keys', 'secret', $stored));
    }

    public static function copies(): \Iterator
    {
        yield 'another project' => ['43', 'database_1_collection_2', 'secret'];
        yield 'another collection' => ['42', 'database_1_collection_3', 'secret'];
        yield 'another attribute' => ['42', 'database_1_collection_2', 'notes'];
    }

    #[DataProvider('copies')]
    public function testAnEncryptedValueCopiedToAnotherSlotIsAnError(string $projectInternalId, string $collection, string $attribute): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $value = $cipher->encrypt('copied value', new Slot('42', 'database_1_collection_2', 'secret'), 1);
        $this->assertSame('copied value', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $value));

        $this->assertReadFails($projectInternalId, $collection, $attribute, $value);
    }

    public function testEncryptRefusesAMissingProjectKey(): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Project key 42-9 not found.');

        $cipher->encrypt('value', new Slot('42', 'database_1_collection_2', 'secret'), 9);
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
     * Store a raw value in the slot's row as it would sit in the column, then read the row back.
     */
    private function storeAndRead(string $projectInternalId, string $collection, string $attribute, string $stored): mixed
    {
        [$database, $row] = $this->slotRow($projectInternalId, $collection);

        return $this->readFrom($database, $collection, $attribute, $stored, $row);
    }

    private function assertReadFails(string $projectInternalId, string $collection, string $attribute, string $stored): void
    {
        [$database, $row] = $this->slotRow($projectInternalId, $collection);

        $error = $this->readError($database, $collection, $attribute, $stored, $row);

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
     * The database that holds a slot's row, and what the row says about its project.
     *
     * @return array{Database, array<string, mixed>}
     */
    private function slotRow(string $projectInternalId, string $collection): array
    {
        return match ($collection) {
            'users' => [$this->dbForPlatform, []],
            'webhooks' => [$this->dbForPlatform, ['projectInternalId' => $projectInternalId]],
            'keys' => [$this->dbForPlatform, ['resourceType' => 'projects', 'resourceInternalId' => $projectInternalId]],
            default => [$this->projectDatabase($projectInternalId), []],
        };
    }

    /**
     * @param array<string, mixed> $row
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
        $id = \uniqid();
        $now = DateTime::now();
        $database->getAdapter()->createDocument($database->getCollection($collection), new Document([
            '$id' => $id,
            '$permissions' => [],
            '$createdAt' => $now,
            '$updatedAt' => $now,
            $attribute => $stored,
            ...$row,
        ]));
        $database->purgeCachedDocument($collection, $id);

        return $authorization->skip(fn () => $database->getDocument($collection, $id))->getAttribute($attribute);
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
