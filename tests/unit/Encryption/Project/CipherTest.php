<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Project;

use Appwrite\Auth\Key;
use Appwrite\Database\Factory;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Withheld;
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
use Utopia\Span\Span;
use Utopia\Span\Storage\Memory as SpanMemory;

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
     * A value read anywhere but the project, collection and attribute it was encrypted for, or altered, is withheld.
     *
     * @param array<string, mixed> $reject
     */
    #[DataProvider('rejects')]
    public function testAValueThatDoesNotMatchWhereItIsStoredOrItsKeyIsWithheld(array $reject): void
    {
        $this->assertWithheld($reject['projectInternalId'], $reject['collection'], $reject['attribute'], $reject['value']);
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

    public function testAProjectKeyValueWhereNoProjectCanBeFoundIsWithheld(): void
    {
        $vector = self::fixture()['vectors'][0];
        $database = $this->ownerlessDatabase();

        $reason = $this->withheldReason($database, $vector['collection'], $vector['attribute'], $vector['value'], []);

        $this->assertStringContainsString('No owning project', $reason);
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

        $this->assertWithheld('42', 'database_1_collection_2', 'secret', \json_encode($value));
    }

    /**
     * The key row decides the cipher: a value whose key row names one this server does not know is never
     * read, and the same value reads again once the row is back on the cipher it was written with.
     */
    public function testAValueWhoseKeyIsForAnUnknownAlgorithmIsWithheld(): void
    {
        $vector = self::vector('secret of a user column');

        $this->setKeyAlgorithm('42-1', 'chacha20-poly1305');
        $this->assertWithheld('42', $vector['collection'], $vector['attribute'], $vector['value']);

        $this->setKeyAlgorithm('42-1', Keys::ALGORITHM);
        $this->assertSame($vector['plaintext'], $this->storeAndRead('42', $vector['collection'], $vector['attribute'], $vector['value']));
    }

    public function testAValueReadsWithTheKeyItsProjectHadWhenItWasWritten(): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));

        $first = $cipher->encrypt('written under version 1', '42', 'database_1_collection_2', 'secret', 1);
        $second = $cipher->encrypt('written under version 2', '42', 'database_1_collection_2', 'secret', 2);

        $this->assertSame('42:1', \json_decode($first, true)['key']);
        $this->assertSame('42:2', \json_decode($second, true)['key']);
        $this->assertSame('written under version 1', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $first));
        $this->assertSame('written under version 2', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $second));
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
        $stored = $cipher->encrypt($vector['plaintext'], $vector['projectInternalId'], 'keys', 'secret', 1);

        $this->assertLessThanOrEqual($size, \strlen($stored));
        $this->assertSame($vector['plaintext'], $this->storeAndRead($vector['projectInternalId'], 'keys', 'secret', $stored));
    }

    public static function truncated(): \Iterator
    {
        yield 'no tag' => [['tag']];
        yield 'no iv' => [['iv']];
        yield 'no data' => [['data']];
        yield 'only the key' => [['data', 'iv', 'tag']];
    }

    /**
     * A value that names a project key but lost fields is withheld: never read as plaintext,
     * and never opened with the server key.
     *
     * @param list<string> $missing
     */
    #[DataProvider('truncated')]
    public function testATruncatedValueIsWithheld(array $missing): void
    {
        $vector = self::vector('secret of a user column');
        $value = \array_diff_key(\json_decode($vector['value'], true), \array_flip($missing));
        [$database] = $this->storedRow('42', $vector['collection']);

        $reason = $this->withheldReason($database, $vector['collection'], $vector['attribute'], \json_encode($value), []);

        $this->assertStringContainsString('42:1', $reason);
    }

    /**
     * One webhook password and one API key secret that do not open leave their project readable:
     * only those two values are withheld, so only that webhook's credentials and that key fail.
     */
    public function testAValueThatDoesNotOpenIsWithheldWithoutFailingItsProject(): void
    {
        $collections = Config::getParam('collections', [])['console'];
        foreach (['projects', 'platforms', 'webhooks', 'keys'] as $id) {
            $this->dbForPlatform->createCollection(Collection::create(id: $id, attributes: $collections[$id]['attributes'], indexes: $collections[$id]['indexes']));
        }
        $authorization = $this->dbForPlatform->getAuthorization();
        $authorization->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document(['$id' => 'project42', '$sequence' => '42', 'name' => 'Project', 'teamId' => 'team', 'teamInternalId' => '1', 'region' => 'default', 'database' => 'mysql://' . self::HOST])));
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $broken = $cipher->encrypt('copied', '43', 'webhooks', 'httpPass', 1);
        $this->storeRaw('webhooks', 'good', ['projectInternalId' => '42', 'httpPass' => $cipher->encrypt('hook secret', '42', 'webhooks', 'httpPass', 1)]);
        $this->storeRaw('webhooks', 'broken', ['projectInternalId' => '42', 'httpPass' => $broken]);
        $this->storeRaw('keys', 'good', ['resourceType' => 'projects', 'resourceInternalId' => '42', 'secret' => $cipher->encrypt('standard_good', '42', 'keys', 'secret', 1)]);
        $this->storeRaw('keys', 'broken', ['resourceType' => 'projects', 'resourceInternalId' => '42', 'secret' => $cipher->encrypt('standard_broken', '42', 'keys', 'secret', 2)]);
        $this->dbForPlatform->purgeCachedDocument('projectKeys', '42-2');
        $authorization->skip(fn () => $this->dbForPlatform->deleteDocument('projectKeys', '42-2'));
        $this->dbForPlatform->purgeCachedDocument('projects', 'project42');

        $project = $authorization->skip(fn () => $this->dbForPlatform->getDocument('projects', 'project42'));

        $passwords = \array_column(\array_map(fn (Document $hook) => $hook->getArrayCopy(), $project->getAttribute('webhooks')), 'httpPass', '$id');
        $this->assertSame('hook secret', $passwords['good']);
        $this->assertInstanceOf(Withheld::class, $passwords['broken']);
        $secrets = \array_column(\array_map(fn (Document $key) => $key->getArrayCopy(), $project->getAttribute('keys')), 'secret', '$id');
        $this->assertSame('standard_good', $secrets['good']);
        $this->assertInstanceOf(Withheld::class, $secrets['broken']);
        $this->assertSame('good', Key::find($project->getAttribute('keys'), 'standard_good')?->getId());
        $this->assertNull(Key::find($project->getAttribute('keys'), 'standard_broken'));

        // A string use of the withheld value fails that use alone
        try {
            $matched = \hash_equals($passwords['broken'], 'guess');
            $this->fail('A withheld value was used as a string: ' . \var_export($matched, true));
        } catch (\TypeError) {
        }
        $this->assertSame('hook secret', $passwords['good']);
    }

    public static function writeBacks(): \Iterator
    {
        yield 'sparse update of another attribute' => [false];
        yield 'full document written back' => [true];
    }

    /**
     * Writing a row back keeps a withheld value exactly as stored: a read failure never erases it.
     */
    #[DataProvider('writeBacks')]
    public function testAWithheldValueIsWrittenBackAsStored(bool $full): void
    {
        $collections = Config::getParam('collections', [])['console'];
        $this->dbForPlatform->createCollection(Collection::create(id: 'webhooks', attributes: $collections['webhooks']['attributes'], indexes: $collections['webhooks']['indexes']));
        $authorization = $this->dbForPlatform->getAuthorization();
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $stored = $cipher->encrypt('hook secret', '43', 'webhooks', 'httpPass', 1);
        $this->storeRaw('webhooks', 'hook', ['projectInternalId' => '42', 'name' => 'Hook', 'httpPass' => $stored]);
        $read = $authorization->skip(fn () => $this->dbForPlatform->getDocument('webhooks', 'hook'));
        $this->assertInstanceOf(Withheld::class, $read->getAttribute('httpPass'));

        $update = $full ? $read->setAttribute('name', 'renamed') : new Document(['name' => 'renamed']);
        $authorization->skip(fn () => $this->dbForPlatform->updateDocument('webhooks', 'hook', $update));

        $row = $this->dbForPlatform->getAdapter()->getDocument($this->dbForPlatform->getCollection('webhooks'), 'hook');
        $this->assertSame('renamed', $row->getAttribute('name'));
        $this->assertSame($stored, $row->getAttribute('httpPass'));
    }

    public static function copies(): \Iterator
    {
        yield 'another project' => ['43', 'database_1_collection_2', 'secret'];
        yield 'another collection' => ['42', 'database_1_collection_3', 'secret'];
        yield 'another attribute' => ['42', 'database_1_collection_2', 'notes'];
    }

    #[DataProvider('copies')]
    public function testAnEncryptedValueCopiedToAnotherProjectCollectionOrAttributeIsWithheld(string $projectInternalId, string $collection, string $attribute): void
    {
        $cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
        $value = $cipher->encrypt('copied value', '42', 'database_1_collection_2', 'secret', 1);
        $this->assertSame('copied value', $this->storeAndRead('42', 'database_1_collection_2', 'secret', $value));

        $this->assertWithheld($projectInternalId, $collection, $attribute, $value);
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
    private function storeAndRead(string $projectInternalId, string $collection, string $attribute, string $stored): mixed
    {
        [$database, $row] = $this->storedRow($projectInternalId, $collection);

        return $this->readFrom($database, $collection, $attribute, $stored, $row);
    }

    private function assertWithheld(string $projectInternalId, string $collection, string $attribute, string $stored): void
    {
        [$database, $row] = $this->storedRow($projectInternalId, $collection);

        $reason = $this->withheldReason($database, $collection, $attribute, $stored, $row);

        // The recorded reason never carries the stored value
        $this->assertStringNotContainsString(\json_decode($stored, true)['data'], $reason);
    }

    /**
     * Read a value that must not open: it reads as a Withheld holding the stored bytes, and the request
     * span records why, so one value that does not open fails only its own uses.
     *
     * @param array<string, mixed> $row
     */
    private function withheldReason(Database $database, string $collection, string $attribute, string $stored, array $row): string
    {
        Span::setStorage(new SpanMemory());
        $span = Span::init('test.read');
        try {
            $read = $this->readFrom($database, $collection, $attribute, $stored, $row);
            $reason = $span->get('encryption.withheld');
        } finally {
            Span::setStorage(null);
        }

        $this->assertInstanceOf(Withheld::class, $read, "A value was read from {$collection}.{$attribute}");
        $this->assertSame($stored, $read->getStored());
        $this->assertIsString($reason);
        $this->assertStringStartsWith("{$collection}.{$attribute} ", $reason);

        return $reason;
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
