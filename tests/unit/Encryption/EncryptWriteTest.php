<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Database\Factory;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Project\Owner;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Migration\Version\V25;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Encryption\Fakes\RecordingSQLite;
use Tests\Unit\Encryption\Fakes\SealedDatabase;
use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\DI\Container;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;
use Utopia\Queue\Message;
use Utopia\Registry\Registry;

/**
 * Writes values through the `encrypt` filter of databases built by the real
 * factory, the way a request writes them, and checks what the column holds.
 */
final class EncryptWriteTest extends TestCase
{
    private const string HOST = 'database_db_main';

    private const array VARIABLES = ['_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V3', '_APP_OPENSSL_KEY_CURRENT'];

    private const string LEGACY_KEY = 'legacy-server-key';

    /** @var array<string, string|false> */
    private array $environment = [];

    private mixed $register = null;

    private Factory $factory;

    private Database $dbForPlatform;

    private Keys $projectKeys;

    /** @var array<string, Database> */
    private array $databases = [];

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_CURRENT=1');
        \putenv('_APP_OPENSSL_KEY_V1=' . self::LEGACY_KEY);
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

        $this->register = $GLOBALS['register'] ?? null;
        $this->start(static fn (): Adapter => new ConnectedMemory());
    }

    /**
     * The platform database of the real factory, on a connection of its own per pool.
     *
     * @param \Closure(): Adapter $connect
     */
    private function start(\Closure $connect): void
    {
        $pools = new Group();
        foreach (['console', self::HOST] as $name) {
            $connection = $connect();
            // One connection each, as the E2E stack runs: a platform write holds it in its transaction while the filter reads keys
            $pools->add(new Pool(new Stack(), $name, 1, static fn (): Adapter => $connection, 1.0));
        }
        $cache = new Cache(new MemoryCache());

        $register = new Registry();
        $register->set('pools', fn () => $pools);
        $register->set('cache', fn () => $cache);
        $register->set('databaseFactory', fn () => fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new Factory($pools, $cache, $authorization));
        $GLOBALS['register'] = $register;

        $this->factory = new Factory($pools, $cache, new Authorization());
        $this->dbForPlatform = $this->factory->platform();
        $this->dbForPlatform->create();

        $schema = Config::getParam('collections', [])['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));
        $this->dbForPlatform->createCollection(Collection::create(id: 'projects', attributes: [
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'smtp', size: 16384, default: [], filters: ['json', 'encrypt']),
            Attribute::string(key: 'oAuthProviders', size: 16384, default: [], filters: ['json', 'encrypt']),
            // An extending image adds its own
            Attribute::string(key: 'ldap', size: 16384, default: [], filters: ['json', 'encrypt']),
            Attribute::string(key: 'secret', size: 16384, filters: ['encrypt']),
            Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
        ]));
        $this->dbForPlatform->createCollection(Collection::create(id: 'users', attributes: [
            Attribute::string(key: 'password', size: 16384, filters: ['encrypt']),
        ]));

        $this->dbForPlatform->createCollection(Collection::create(id: 'webhooks', attributes: [
            Attribute::id(key: 'projectInternalId'),
            Attribute::string(key: 'name', size: 128),
            Attribute::text(key: 'httpPass', size: 65535, filters: ['encrypt']),
        ]));

        $this->projectKeys = new Keys($this->dbForPlatform, new Env());
    }

    protected function tearDown(): void
    {
        $GLOBALS['register'] = $this->register;

        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testANewProjectIsStoredWithKeyVersionOne(): void
    {
        $sequence = $this->newProject('alpha');
        $project = $this->skip(fn () => $this->dbForPlatform->getDocument('projects', 'alpha'));

        $this->assertSame(1, $project->getAttribute('encryptionKeyVersion'));
        $this->assertFalse($this->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $sequence . '-1'))->isEmpty());

        $this->assertSame($project->getCreatedAt(), $project->getUpdatedAt());

        foreach (['smtp', 'oAuthProviders', 'ldap'] as $attribute) {
            $this->assertSame($sequence . ':1', $this->stored($this->dbForPlatform, 'projects', 'alpha', $attribute)['key'] ?? null);
            $this->assertSame([], $project->getAttribute($attribute));
        }
    }

    #[DataProvider('emptyValues')]
    public function testAnEmptyValueIsEncryptedAndReadsBack(string $empty): void
    {
        $sequence = $this->newProject('alpha');
        $database = $this->projectDatabase($sequence);

        foreach (['database_1_collection_1', 'variables'] as $collection) {
            $this->secrets($database, $collection);
            $this->skip(fn () => $database->createDocument($collection, new Document(['$id' => 'one', 'secret' => $empty])));

            $this->assertSame($sequence . ':1', $this->stored($database, $collection, 'one', 'secret')['key'] ?? null);
            $this->assertSame($empty, $this->read($database, $collection, 'one', 'secret'));
        }
    }

    #[DataProvider('emptyValues')]
    public function testAnEmptyValueStoredAsItIsReadsOnlyInAProjectRow(string $empty): void
    {
        // With a key too: the row keeps what it was created with
        $sequence = $this->newProject('alpha');
        $this->storeRaw($this->dbForPlatform, 'projects', ['$id' => 'keyed', 'encryptionKeyVersion' => 1, 'secret' => $empty]);
        $this->assertSame($empty, $this->read($this->dbForPlatform, 'projects', 'keyed', 'secret'));

        $database = $this->projectDatabase($sequence);
        $this->storeRaw($database, 'secrets', ['$id' => 'one', 'secret' => $empty]);

        $this->expectException(\ValueError::class);
        $this->read($database, 'secrets', 'one', 'secret');
    }

    /**
     * @return array<string, array{string}>
     */
    public static function emptyValues(): array
    {
        return [
            'text' => [''],
            'list' => ['[]'],
            'object' => ['{}'],
        ];
    }

    public function testAnEmptyValueWithoutAKeyIsNeverWritten(): void
    {
        $this->assertWriteRefused($this->projectDatabase('999'), 'not found', value: '');
    }

    #[DataProvider('emptyValues')]
    public function testANewProjectRowKeepsAnyEmptyValueAsItIs(string $empty): void
    {
        // No key version either: the row needs only to have no internal id yet
        $this->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document(['$id' => 'empty', 'name' => 'Empty', 'secret' => $empty])));

        $raw = $this->skip(fn () => $this->dbForPlatform->skipFilters(fn () => $this->dbForPlatform->getDocument('projects', 'empty'), ['encrypt']))->getAttribute('secret');
        $this->assertSame($empty, $raw);
        $this->assertSame($empty, $this->read($this->dbForPlatform, 'projects', 'empty', 'secret'));
        $this->assertSame([], $this->stored($this->dbForPlatform, 'projects', 'empty', 'ldap'));
        $this->assertSame([], $this->read($this->dbForPlatform, 'projects', 'empty', 'ldap'));
    }

    public function testANewProjectRowWithAnyOtherValueIsNeverWritten(): void
    {
        foreach ([['ldap' => ['host' => 'plain text']], ['secret' => 'plain text']] as $values) {
            try {
                $this->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document(['$id' => 'new', 'name' => 'New', ...$values])));
                $this->fail('A project row was written without a project key.');
            } catch (\Throwable $error) {
                $this->assertStringContainsString('No owning project', $error->getMessage());
            }
        }

        $this->assertSame(0, $this->skip(fn () => $this->dbForPlatform->count('projects')));
    }

    /**
     * @param array<string, mixed> $smtp
     */
    #[DataProvider('settings')]
    public function testMigrateGivesAProjectMadeBeforeProjectKeysItsKey(array $smtp): void
    {
        $sequence = $this->keylessProject('alpha', $smtp);

        $migration = new class ($this->dbForPlatform) extends V25 {
            public function __construct(Database $database)
            {
                $this->dbForProject = $database;
                $this->dbForPlatform = $database;
                $this->project = new Document(['$id' => Owner::CONSOLE_PROJECT, '$sequence' => Owner::CONSOLE_PROJECT]);
                $this->collections = ['console' => []];
            }
        };
        \ob_start();
        try {
            $this->skip(fn () => $migration->execute());
        } finally {
            \ob_end_clean();
        }

        $this->assertSame(1, $this->read($this->dbForPlatform, 'projects', 'alpha', 'encryptionKeyVersion'));
        $this->assertSame($sequence . ':1', $this->stored($this->dbForPlatform, 'projects', 'alpha', 'smtp')['key'] ?? null);
        $this->assertSame($smtp, $this->read($this->dbForPlatform, 'projects', 'alpha', 'smtp'));
    }

    /**
     * @return array<string, array{array<string, mixed>}>
     */
    public static function settings(): array
    {
        return [
            'empty' => [[]],
            'with smtp' => [['enabled' => true, 'password' => 'plain text']],
        ];
    }

    public function testAProjectWithoutAKeyAndWithEmptySettingsStillUpdates(): void
    {
        $this->keylessProject('alpha');

        $this->skip(fn () => $this->dbForPlatform->updateDocument('projects', 'alpha', new Document(['name' => 'after'])));

        $this->assertSame('after', $this->read($this->dbForPlatform, 'projects', 'alpha', 'name'));
        $this->assertSame([], $this->stored($this->dbForPlatform, 'projects', 'alpha', 'smtp'));
        $this->assertSame([], $this->read($this->dbForPlatform, 'projects', 'alpha', 'smtp'));
    }

    public function testAValueIsWrittenWithItsProjectKeyAndReadsBack(): void
    {
        $sequence = $this->newProject('alpha');
        $database = $this->projectDatabase($sequence);

        $this->skip(fn () => $database->createDocument('secrets', new Document(['$id' => 'one', 'secret' => 'plain text'])));

        $stored = $this->stored($database, 'secrets', 'one', 'secret');
        // The method and master version live on the key row, never in the value
        $this->assertSame(['data', 'iv', 'tag', 'key'], \array_keys($stored));
        $this->assertSame($sequence . ':1', $stored['key']);
        $this->assertSame('plain text', $this->read($database, 'secrets', 'one', 'secret'));
    }

    public function testAValueWrittenInOneProjectDoesNotReadInAnother(): void
    {
        $alpha = $this->projectDatabase($this->newProject('alpha'));
        $beta = $this->projectDatabase($this->newProject('beta'));

        $this->skip(fn () => $alpha->createDocument('secrets', new Document(['$id' => 'one', 'secret' => 'plain text'])));
        $raw = $this->skip(fn () => $alpha->skipFilters(fn () => $alpha->getDocument('secrets', 'one'), ['encrypt']))->getAttribute('secret');
        $this->storeRaw($beta, 'secrets', ['$id' => 'one', 'secret' => $raw]);

        $this->expectException(\RuntimeException::class);
        $this->read($beta, 'secrets', 'one', 'secret');
    }

    public function testADrmContentKeyIsWrittenWithItsProjectKeyAndReadsBack(): void
    {
        $sequence = $this->newProject('alpha');
        $database = $this->projectDatabase($sequence);
        $this->drmKeys($database);
        $this->storeDrmKey($database);

        $stored = $this->stored($database, 'videosDrmKeys', 'one', 'value');
        $this->assertSame(['data', 'iv', 'tag', 'key'], \array_keys($stored));
        $this->assertSame($sequence . ':1', $stored['key']);
        $this->assertStringNotContainsString('00112233445566778899aabbccddeeff', (string) \json_encode($stored));
        $this->assertSame('00112233445566778899aabbccddeeff', $this->read($database, 'videosDrmKeys', 'one', 'value'));
    }

    public function testADrmContentKeyOfADedicatedDatabaseIsWrittenWithTheServerKeyAndReadsBack(): void
    {
        $database = $this->dedicated();
        $this->drmKeys($database);
        $this->storeDrmKey($database);

        $stored = $this->stored($database, 'videosDrmKeys', 'one', 'value');
        $this->assertSame(['data', 'method', 'iv', 'tag', 'version'], \array_keys($stored));
        $this->assertSame('aes-128-gcm', $stored['method']);
        $this->assertArrayNotHasKey('key', $stored);
        $this->assertStringNotContainsString('00112233445566778899aabbccddeeff', (string) \json_encode($stored));
        $this->assertSame('00112233445566778899aabbccddeeff', $this->read($database, 'videosDrmKeys', 'one', 'value'));
    }

    public function testADrmContentKeyWrittenInOneProjectDoesNotReadInAnother(): void
    {
        $alpha = $this->projectDatabase($this->newProject('alpha'));
        $beta = $this->projectDatabase($this->newProject('beta'));
        $this->drmKeys($alpha);
        $this->drmKeys($beta);
        $this->storeDrmKey($alpha);
        $raw = $this->skip(fn () => $alpha->skipFilters(fn () => $alpha->getDocument('videosDrmKeys', 'one'), ['encrypt']))->getAttribute('value');
        $this->storeRaw($beta, 'videosDrmKeys', [
            '$id' => 'one',
            'videoId' => 'v1',
            'videoInternalId' => '1',
            'scheme' => 'cenc',
            'kid' => '0123456789abcdef0123456789abcdef',
            'value' => $raw,
        ]);

        $this->expectException(\RuntimeException::class);
        $this->read($beta, 'videosDrmKeys', 'one', 'value');
    }

    public function testAValueOfAProjectWithoutAKeyIsNeverWritten(): void
    {
        $sequence = $this->keylessProject('alpha');

        // Writes only read the version: `migrate` gives a project its key
        $this->assertWriteRefused($this->projectDatabase($sequence), 'has no encryption key version');
        $this->assertTrue($this->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $sequence . '-1'))->isEmpty());
        $this->dbForPlatform->purgeCachedDocument('projects', 'alpha');
        $this->assertSame(0, $this->skip(fn () => $this->dbForPlatform->getDocument('projects', 'alpha'))->getAttribute('encryptionKeyVersion'));
    }

    public function testAProjectRowWithoutAKeyIsNeverWritten(): void
    {
        $this->keylessProject('alpha');

        try {
            $this->skip(fn () => $this->dbForPlatform->updateDocument('projects', 'alpha', new Document(['smtp' => ['enabled' => true]])));
            $this->fail('A project row was written without a project key.');
        } catch (\Throwable $error) {
            $this->assertStringContainsString('has no encryption key version', $error->getMessage());
        }

        $this->dbForPlatform->purgeCachedDocument('projects', 'alpha');
        $project = $this->skip(fn () => $this->dbForPlatform->getDocument('projects', 'alpha'));
        $this->assertSame(0, $project->getAttribute('encryptionKeyVersion'));
        $this->assertSame([], $project->getAttribute('smtp'));
    }

    public function testABulkUpdateOfAProjectRowWithoutAKeyIsNeverWritten(): void
    {
        $this->keylessProject('alpha');

        try {
            $this->skip(fn () => $this->dbForPlatform->updateDocuments('projects', new Document(['smtp' => ['enabled' => true]]), [Query::equal('$id', ['alpha'])]));
            $this->fail('A project row was written without a project key.');
        } catch (\Throwable $error) {
            // One document stands for every row, so it names no project
            $this->assertStringContainsString('No owning project', $error->getMessage());
        }

        $this->dbForPlatform->purgeCachedDocument('projects', 'alpha');
        $this->assertSame([], $this->skip(fn () => $this->dbForPlatform->getDocument('projects', 'alpha'))->getAttribute('smtp'));
    }

    public function testABulkUpdateWritesEveryRowWithItsProjectKey(): void
    {
        $sequence = $this->newProject('alpha');
        $database = $this->projectDatabase($sequence);
        foreach (['one', 'two'] as $id) {
            $this->skip(fn () => $database->createDocument('secrets', new Document(['$id' => $id, 'secret' => 'before'])));
        }

        $this->skip(fn () => $database->updateDocuments('secrets', new Document(['secret' => 'after'])));

        foreach (['one', 'two'] as $id) {
            $this->assertSame($sequence . ':1', $this->stored($database, 'secrets', $id, 'secret')['key']);
            $this->assertSame('after', $this->read($database, 'secrets', $id, 'secret'));
        }
    }

    /**
     * As an account's email or phone update voids the pending invites of a console user: one document stands for every
     * row and names no collection, so the library's tells the owner.
     */
    public function testABulkUpdateOfConsoleRowsIsWrittenWithTheConsoleKey(): void
    {
        $this->projectKeys->create(new Document(['$id' => Owner::CONSOLE_PROJECT, '$sequence' => Owner::CONSOLE_PROJECT]), 1);
        $this->secrets($this->dbForPlatform, 'memberships');
        foreach (['one', 'two'] as $id) {
            $this->skip(fn () => $this->dbForPlatform->createDocument('memberships', new Document(['$id' => $id, 'secret' => 'before'])));
        }

        $this->skip(fn () => $this->dbForPlatform->updateDocuments('memberships', new Document(['secret' => ''])));

        foreach (['one', 'two'] as $id) {
            $this->assertSame('console:1', $this->stored($this->dbForPlatform, 'memberships', $id, 'secret')['key'] ?? null);
            $this->assertSame('', $this->read($this->dbForPlatform, 'memberships', $id, 'secret'));
        }
    }

    public function testABulkUpdateOfPlatformRowsThatNameTheirProjectIsNeverWritten(): void
    {
        $sequence = $this->newProject('alpha');
        $this->skip(fn () => $this->dbForPlatform->createDocument('webhooks', new Document(['$id' => 'hook', 'projectInternalId' => $sequence, 'httpPass' => 'before'])));

        try {
            $this->skip(fn () => $this->dbForPlatform->updateDocuments('webhooks', new Document(['httpPass' => 'after'])));
            $this->fail('Rows of several projects were written with one key.');
        } catch (\Throwable $error) {
            $this->assertStringContainsString('No owning project', $error->getMessage());
        }

        $this->assertSame('before', $this->read($this->dbForPlatform, 'webhooks', 'hook', 'httpPass'));
    }

    #[DataProvider('emptyValues')]
    public function testABulkUpdateOfProjectRowsNeverStoresAnEmptyValueAsItIs(string $empty): void
    {
        // Its document has no internal id either, but it is no new row: the rows it matches may have keys
        $sequence = $this->newProject('alpha');
        $this->skip(fn () => $this->dbForPlatform->updateDocument('projects', 'alpha', new Document(['secret' => 'before'])));

        try {
            $this->skip(fn () => $this->dbForPlatform->updateDocuments('projects', new Document(['secret' => $empty])));
            $this->fail('An empty value was stored unencrypted in the row of a project with a key.');
        } catch (\Throwable $error) {
            $this->assertStringContainsString('No owning project', $error->getMessage());
        }

        $this->assertSame($sequence . ':1', $this->stored($this->dbForPlatform, 'projects', 'alpha', 'secret')['key'] ?? null);
        $this->assertSame('before', $this->read($this->dbForPlatform, 'projects', 'alpha', 'secret'));
    }

    /**
     * An aggregate's group names no collection, or the join's alias: only the library knows which one it was read from.
     */
    public function testAnAggregateOverAJoinDecodesWithTheJoinedCollection(): void
    {
        // Memory has no joins
        $this->start(static fn (): Adapter => new SQLite(new \PDO('sqlite::memory:')));

        // The library refuses to group by an attribute under `encrypt` itself. The adapter is the platform's own, so are its rows
        $platform = new SealedDatabase($this->dbForPlatform->getAdapter(), new Cache(new MemoryCache()));
        $platform->setAuthorization($this->dbForPlatform->getAuthorization());

        $this->projectKeys->create(new Document(['$id' => Owner::CONSOLE_PROJECT, '$sequence' => Owner::CONSOLE_PROJECT]), 1);
        // `teams` has no owner of its own, so a secret decoded as its value, or as one of `invite`, is refused
        $platform->createCollection(Collection::create(id: 'teams', attributes: [Attribute::string(key: 'name', size: 128)]));
        $platform->createCollection(Collection::create(id: 'memberships', attributes: [
            Attribute::string(key: 'teamId', size: 128),
            Attribute::string(key: 'secret', size: 16384, filters: ['sealed']),
        ]));
        $this->skip(fn () => $platform->createDocument('teams', new Document(['$id' => 'team', 'name' => 'Team'])));
        $this->skip(fn () => $platform->createDocument('memberships', new Document(['$id' => 'one', 'teamId' => 'team', 'secret' => 'plain text'])));

        $rows = $this->skip(fn () => $platform->aggregate('teams', [
            Query::count('*', 'total'),
            Query::join('memberships', 'invite', [Query::on('$id', 'teamId')]),
            Query::groupBy(['invite.secret']),
        ]));

        $this->assertCount(1, $rows);
        $this->assertSame('plain text', $rows[0]['invite.secret']);
    }

    public function testABulkUpdateOfAProjectWithoutAKeyIsNeverWritten(): void
    {
        $sequence = $this->keylessProject('alpha');
        $database = $this->projectDatabase($sequence);
        $this->storeRaw($database, 'secrets', ['$id' => 'one', 'secret' => '']);

        try {
            $this->skip(fn () => $database->updateDocuments('secrets', new Document(['secret' => 'after'])));
            $this->fail('A value was written without a project key.');
        } catch (\Throwable $error) {
            $this->assertStringContainsString('has no encryption key version', $error->getMessage());
        }

        $row = $this->skip(fn () => $database->skipFilters(fn () => $database->getDocument('secrets', 'one'), ['encrypt']));
        $this->assertSame('', $row->getAttribute('secret'));
    }

    public function testADatabaseOfTheProjectsOwnEncryptsWithTheVersionItWasOpenedWith(): void
    {
        $sequence = $this->newProject('alpha');
        $this->projectDatabase($sequence);
        $database = $this->factory->tenant(new Document(['database' => '', 'type' => '']), new Document([
            '$id' => 'alpha',
            '$sequence' => $sequence,
            'database' => 'mysql://' . self::HOST,
            'encryptionKeyVersion' => 1,
        ]));
        // Without its row, a write that looked the version up would refuse to encrypt
        $this->skip(fn () => $this->dbForPlatform->deleteDocument('projects', 'alpha'));

        $this->skip(fn () => $database->createDocument('secrets', new Document(['$id' => 'one', 'secret' => 'plain text'])));

        $this->assertSame($sequence . ':1', $this->stored($database, 'secrets', 'one', 'secret')['key']);
        $this->assertSame('plain text', $this->read($database, 'secrets', 'one', 'secret'));
    }

    public function testAProjectDatabaseEncryptsWithTheVersionItWasOpenedWith(): void
    {
        $sequence = $this->newProject('alpha');
        $database = $this->projectDatabase($sequence);
        // Without its row, a write that looked the version up would refuse to encrypt
        $this->skip(fn () => $this->dbForPlatform->deleteDocument('projects', 'alpha'));

        $this->skip(fn () => $database->createDocument('secrets', new Document(['$id' => 'one', 'secret' => 'plain text'])));

        $this->assertSame($sequence . ':1', $this->stored($database, 'secrets', 'one', 'secret')['key']);
        $this->assertSame('plain text', $this->read($database, 'secrets', 'one', 'secret'));
    }

    public function testAnUpdateThatOmitsAnEncryptedValueKeepsItsPlaintext(): void
    {
        $sequence = $this->newProject('alpha');
        $this->skip(fn () => $this->dbForPlatform->createDocument('webhooks', new Document(['$id' => 'hook', 'projectInternalId' => $sequence, 'name' => 'before', 'httpPass' => 'secret'])));

        $this->skip(fn () => $this->dbForPlatform->updateDocument('webhooks', 'hook', new Document(['name' => 'after'])));

        $this->assertSame($sequence . ':1', $this->stored($this->dbForPlatform, 'webhooks', 'hook', 'httpPass')['key']);
        $this->assertSame('secret', $this->read($this->dbForPlatform, 'webhooks', 'hook', 'httpPass'));
    }

    /**
     * @param 'request'|'worker' $process
     */
    #[DataProvider('processes')]
    public function testAPlatformRowOfTheProjectBeingServedNeedsNoVersionQuery(string $process): void
    {
        $connection = $this->startRecording();
        $alpha = $this->newProject('alpha');
        $database = $this->platformServing('alpha', $process);

        $connection->finds = [];
        foreach ($this->projectRows($alpha) as $collection => [$attribute, $row]) {
            $database->getAuthorization()->skip(fn () => $database->createDocument($collection, new Document(['$id' => 'one', $attribute => 'plain text', ...$row])));
            // An update encrypts the row's value again, whatever it changes
            $database->getAuthorization()->skip(fn () => $database->updateDocument($collection, 'one', new Document(['name' => 'after'])));
        }
        $this->assertNotContains('projects', $connection->finds);

        foreach ($this->projectRows($alpha) as $collection => [$attribute]) {
            $this->assertSame($alpha . ':1', $this->stored($this->dbForPlatform, $collection, 'one', $attribute)['key'], $collection);
            $this->assertSame('plain text', $this->read($this->dbForPlatform, $collection, 'one', $attribute), $collection);
        }
    }

    /**
     * @param 'request'|'worker' $process
     */
    #[DataProvider('processes')]
    public function testAPlatformRowOfAnotherProjectIsWrittenWithThatProjectsVersion(string $process): void
    {
        $connection = $this->startRecording();
        $this->newProject('alpha');
        $beta = $this->newProject('beta');
        $this->rotate('beta', 2);
        $database = $this->platformServing('alpha', $process);

        foreach ($this->projectRows($beta) as $collection => [$attribute, $row]) {
            $connection->finds = [];
            $database->getAuthorization()->skip(fn () => $database->createDocument($collection, new Document(['$id' => 'one', $attribute => 'plain text', ...$row])));

            $this->assertSame(['projects'], $connection->finds, $collection);
            $this->assertSame($beta . ':2', $this->stored($this->dbForPlatform, $collection, 'one', $attribute)['key'], $collection);
        }
    }

    /**
     * @param 'request'|'worker' $process
     */
    #[DataProvider('processes')]
    public function testAPlatformRowOfAProjectReadBeforeItHadAKeyTakesTheVersionOfItsRow(string $process): void
    {
        $connection = $this->startRecording();
        $alpha = $this->keylessProject('alpha');
        $database = $this->platformServing('alpha', $process);
        $this->rotate('alpha', 1);

        $connection->finds = [];
        $database->getAuthorization()->skip(fn () => $database->createDocument('webhooks', new Document(['$id' => 'one', 'projectInternalId' => $alpha, 'httpPass' => 'plain text'])));

        $this->assertSame(['projects'], $connection->finds);
        $this->assertSame($alpha . ':1', $this->stored($this->dbForPlatform, 'webhooks', 'one', 'httpPass')['key']);
    }

    /**
     * @param 'request'|'worker' $process
     */
    #[DataProvider('processes')]
    public function testProjectsServedAtTheSameTimeKeepTheirOwnVersions(string $process): void
    {
        // Both draw the pool's one connection in turn
        $connection = $this->startRecording();
        $projects = ['alpha' => $this->newProject('alpha'), 'beta' => $this->newProject('beta')];
        $this->rotate('beta', 2);
        $databases = [];
        foreach (\array_keys($projects) as $id) {
            $databases[$id] = $this->platformServing($id, $process);
        }

        $connection->finds = [];
        foreach (['first', 'second'] as $round) {
            foreach ($projects as $id => $sequence) {
                $databases[$id]->getAuthorization()->skip(fn () => $databases[$id]->createDocument('webhooks', new Document(['$id' => $id . $round, 'projectInternalId' => $sequence, 'httpPass' => 'plain text'])));
            }
        }
        $this->assertNotContains('projects', $connection->finds);

        foreach (['first', 'second'] as $round) {
            $this->assertSame($projects['alpha'] . ':1', $this->stored($this->dbForPlatform, 'webhooks', 'alpha' . $round, 'httpPass')['key']);
            $this->assertSame($projects['beta'] . ':2', $this->stored($this->dbForPlatform, 'webhooks', 'beta' . $round, 'httpPass')['key']);
        }
    }

    /**
     * @return array<string, array{string}>
     */
    public static function processes(): array
    {
        return [
            'a request' => ['request'],
            'a job' => ['worker'],
        ];
    }

    public function testConsoleValuesUseTheConsoleKey(): void
    {
        $this->projectKeys->create(new Document(['$id' => Owner::CONSOLE_PROJECT, '$sequence' => Owner::CONSOLE_PROJECT]), 1);

        $this->skip(fn () => $this->dbForPlatform->createDocument('users', new Document(['$id' => 'admin', 'password' => 'hash'])));

        $this->assertSame('console:1', $this->stored($this->dbForPlatform, 'users', 'admin', 'password')['key']);
        $this->assertSame('hash', $this->read($this->dbForPlatform, 'users', 'admin', 'password'));
    }

    public function testAConsoleValueWithoutTheConsoleKeyIsNeverWritten(): void
    {
        $this->assertWriteRefused($this->dbForPlatform, 'has no encryption key version', 'users', 'password');
    }

    public function testADedicatedDatabaseKeepsTheServerKey(): void
    {
        $database = $this->dedicated();

        $this->skip(fn () => $database->createDocument('secrets', new Document(['$id' => 'one', 'secret' => 'plain text'])));

        // The legacy envelope: the current server key version, no project key
        $stored = $this->stored($database, 'secrets', 'one', 'secret');
        $this->assertSame(['data', 'method', 'iv', 'tag', 'version'], \array_keys($stored));
        $this->assertSame('1', $stored['version']);
        $this->assertSame('plain text', $this->read($database, 'secrets', 'one', 'secret'));
        $this->assertSame(0, $this->skip(fn () => $this->dbForPlatform->count('projectKeys')));
    }

    #[DataProvider('emptyValues')]
    public function testADedicatedDatabasesOwnProjectsTableEncryptsEmptyValues(string $empty): void
    {
        $database = $this->dedicated();
        $this->secrets($database, 'projects');

        $this->skip(fn () => $database->createDocument('projects', new Document(['$id' => 'one', 'secret' => $empty])));

        $this->assertSame('1', $this->stored($database, 'projects', 'one', 'secret')['version'] ?? null);
        $this->assertSame($empty, $this->read($database, 'projects', 'one', 'secret'));
    }

    public function testAValueOfAProjectThatDoesNotExistIsNeverWritten(): void
    {
        $this->assertWriteRefused($this->projectDatabase('999'));
    }

    /**
     * A project's dedicated database: its own tables in namespace ''.
     */
    private function dedicated(): Database
    {
        $database = (new Database(new ConnectedMemory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('')
            ->setAuthorization($this->dbForPlatform->getAuthorization());
        $database->create();
        $this->secrets($database);

        return $database;
    }

    private function assertWriteRefused(Database $database, string $reason = '', string $collection = 'secrets', string $attribute = 'secret', string $value = 'plain text'): void
    {
        try {
            $this->skip(fn () => $database->createDocument($collection, new Document(['$id' => 'one', $attribute => $value])));
            $this->fail('A value was written without a project key.');
        } catch (\Throwable $error) {
            $this->assertStringNotContainsString('plain text', $error->getMessage());
            $this->assertStringContainsString($reason, $error->getMessage());
        }

        $this->assertSame(0, $this->skip(fn () => $database->count($collection)));
    }

    /**
     * A project as the create endpoints make it: the row at version 1, its first key, then the row again under that key,
     * in one transaction.
     */
    private function newProject(string $id): string
    {
        return $this->skip(fn () => $this->dbForPlatform->withTransaction(function () use ($id): string {
            $project = $this->dbForPlatform->createDocument('projects', new Document(['$id' => $id, 'name' => $id, 'encryptionKeyVersion' => 1]));
            $this->projectKeys->create($project, 1);
            $this->dbForPlatform->updateDocument('projects', $id, new Document());

            return $project->getSequence();
        }));
    }

    /**
     * A project made before project keys: version 0, its encrypted attributes under the server key.
     *
     * @param array<string, mixed> $smtp
     */
    private function keylessProject(string $id, array $smtp = []): string
    {
        $legacy = function (string $plain): string {
            $iv = \random_bytes(12);
            $tag = '';
            $data = \openssl_encrypt($plain, 'aes-128-gcm', self::LEGACY_KEY, 0, $iv, $tag);

            return \json_encode(['data' => $data, 'method' => 'aes-128-gcm', 'iv' => \bin2hex($iv), 'tag' => \bin2hex($tag), 'version' => '1'], JSON_UNESCAPED_SLASHES);
        };

        $this->storeRaw($this->dbForPlatform, 'projects', [
            '$id' => $id,
            'name' => $id,
            'smtp' => $legacy(\json_encode($smtp)),
            'oAuthProviders' => $legacy('[]'),
            'encryptionKeyVersion' => 0,
        ]);
        $project = $this->skip(fn () => $this->dbForPlatform->getDocument('projects', $id));
        // Read once through the filter: a seed encrypted a second time would read back as its own JSON
        $this->assertSame($smtp, $project->getAttribute('smtp'));

        return $project->getSequence();
    }

    /**
     * The platform of {@see self::start()} on a SQLite connection that records its queries, with the
     * collections whose rows belong to a project.
     */
    private function startRecording(): RecordingSQLite
    {
        $connection = new RecordingSQLite();
        $this->start(static fn (): Adapter => $connection);

        $schemas = [
            'installations' => ['projectInternalId', 'personalAccessToken'],
            'schedules' => ['projectInternalId', 'data'],
            'keys' => ['resourceInternalId', 'secret'],
        ];
        foreach ($schemas as $collection => [$owner, $attribute]) {
            $this->dbForPlatform->createCollection(Collection::create(id: $collection, attributes: [
                Attribute::id(key: $owner),
                Attribute::string(key: 'resourceType', size: 128),
                Attribute::string(key: 'name', size: 128),
                Attribute::text(key: $attribute, size: 65535, filters: ['encrypt']),
            ]));
        }

        return $connection;
    }

    /**
     * Each kind of platform row a project writes: its encrypted attribute, and what names its project.
     *
     * @return array<string, array{string, array<string, string>}>
     */
    private function projectRows(string $sequence): array
    {
        return [
            'webhooks' => ['httpPass', ['projectInternalId' => $sequence]],
            'installations' => ['personalAccessToken', ['projectInternalId' => $sequence]],
            'schedules' => ['data', ['resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'projectInternalId' => $sequence]],
            'keys' => ['secret', ['resourceType' => RESOURCE_TYPE_PROJECTS, 'resourceInternalId' => $sequence]],
        ];
    }

    /**
     * The `dbForPlatform` of a request or a job of a project, from the resources that process registers.
     *
     * @param 'request'|'worker' $process
     */
    private function platformServing(string $projectId, string $process): Database
    {
        $register = $GLOBALS['register'];
        $container = new Container();
        $container->set('register', static fn (): Registry => $register);
        $container->set('pools', static fn (): Group => $register->get('pools'));
        $container->set('cache', static fn (): Cache => $register->get('cache'));
        $container->set('console', static fn (): Document => new Document(['$id' => 'console', '$sequence' => 'console']));

        if ($process === 'worker') {
            (require __DIR__ . '/../../../app/init/worker/message.php')($container);
            $container->set('message', static fn (): Message => new Message(['pid' => 'pid', 'queue' => 'v1-tests', 'timestamp' => 0, 'payload' => ['project' => ['$id' => $projectId]]]));
        } else {
            (require __DIR__ . '/../../../app/init/resources/request.php')($container);
            $container->set('authorization', static fn (): Authorization => new Authorization());
            $container->set('projectId', static fn (): string => $projectId);
            // As the request's own, without its statement timeout, which SQLite does not have
            $container->set('dbForPlatform', static fn (Factory $databaseFactory): Database => $databaseFactory->platform(), ['databaseFactory']);
        }

        $this->assertSame($projectId, $container->get('project')->getId());

        return $container->get('dbForPlatform');
    }

    /**
     * Give a project the key of a version, and make it the one it writes with.
     */
    private function rotate(string $id, int $version): void
    {
        $this->skip(function () use ($id, $version): void {
            $this->projectKeys->create($this->dbForPlatform->getDocument('projects', $id), $version);
            $this->dbForPlatform->updateDocument('projects', $id, new Document(['encryptionKeyVersion' => $version]));
        });
    }

    /**
     * Store a row through the adapter: encode filters run even when skipped, and the column must hold exactly what is given.
     *
     * @param array<string, mixed> $row
     */
    private function storeRaw(Database $database, string $collection, array $row): void
    {
        $now = DateTime::now();
        $database->getAdapter()->createDocument($database->getCollection($collection), new Document([
            '$permissions' => [],
            '$createdAt' => $now,
            '$updatedAt' => $now,
            ...$row,
        ]));
        $database->purgeCachedDocument($collection, $row['$id']);
    }

    private function projectDatabase(string $sequence): Database
    {
        if (!isset($this->databases[$sequence])) {
            // As a request opens it: from the project's row as read at its start
            $row = $this->skip(fn () => $this->dbForPlatform->findOne('projects', [Query::equal('$sequence', [$sequence])]));
            $database = $this->factory->project(new Document([
                '$id' => 'project' . $sequence,
                '$sequence' => $sequence,
                'database' => 'mysql://' . self::HOST,
                'encryptionKeyVersion' => $row->getAttribute('encryptionKeyVersion', 0),
            ]));
            $database->create();
            $this->secrets($database);
            $this->databases[$sequence] = $database;
        }

        return $this->databases[$sequence];
    }

    private function secrets(Database $database, string $id = 'secrets'): void
    {
        $database->createCollection(Collection::create(id: $id, attributes: [
            Attribute::string(key: 'secret', size: 16384, filters: ['encrypt']),
        ]));
    }

    private function drmKeys(Database $database): void
    {
        $schema = Config::getParam('collections', [])['projects']['videosDrmKeys'];
        $database->createCollection(Collection::create(
            id: 'videosDrmKeys',
            attributes: $schema['attributes'],
            indexes: $schema['indexes'],
        ));
    }

    private function storeDrmKey(Database $database): void
    {
        $this->skip(fn () => $database->createDocument('videosDrmKeys', new Document([
            '$id' => 'one',
            'videoId' => 'v1',
            'videoInternalId' => '1',
            'scheme' => 'cenc',
            'kid' => '0123456789abcdef0123456789abcdef',
            'value' => '00112233445566778899aabbccddeeff',
        ])));
    }

    /**
     * The stored JSON of an encrypted attribute, as the column holds it.
     *
     * @return array<string, mixed>
     */
    private function stored(Database $database, string $collection, string $id, string $attribute): array
    {
        $database->purgeCachedDocument($collection, $id);
        $raw = $this->skip(fn () => $database->skipFilters(fn () => $database->getDocument($collection, $id), ['encrypt']))->getAttribute($attribute);

        return \json_decode(\is_string($raw) ? $raw : \json_encode($raw), true);
    }

    private function read(Database $database, string $collection, string $id, string $attribute): mixed
    {
        $database->purgeCachedDocument($collection, $id);

        return $this->skip(fn () => $database->getDocument($collection, $id))->getAttribute($attribute);
    }

    private function skip(callable $callback): mixed
    {
        return $this->dbForPlatform->getAuthorization()->skip($callback);
    }
}
