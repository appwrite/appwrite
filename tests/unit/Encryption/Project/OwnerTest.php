<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Project;

use Appwrite\Database\Factory;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Project\Owner;
use Appwrite\Encryption\Wrapper\Env;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;

require_once __DIR__ . '/../../../../src/Appwrite/Platform/Modules/Databases/Constants.php';

/**
 * {@see Owner}: the project that owns an encrypted value, from where its row lives.
 */
final class OwnerTest extends TestCase
{
    private const string HOST = 'database_db_main';

    private const string PROJECT_INTERNAL_ID = '7';

    private const string MASTER_KEY = '_APP_OPENSSL_KEY_V3';

    private const string PLATFORM_OWNER_CASES = __DIR__ . '/../../../resources/encryption/platform-owners.json';

    /**
     * Every encrypted attribute of the platform database, a row of its collection,
     * and the project that row belongs to, as `collection.attribute` with an optional
     * `#case` for another row of the same attribute. A new encrypted platform attribute fails
     * {@see self::testEveryEncryptedPlatformAttributeHasAnOwner()} until it is listed here.
     */
    private const array PLATFORM_OWNERS = [
        'projects.smtp' => [['$id' => 'project42', '$sequence' => '42'], '42'],
        'projects.oAuthProviders' => [['$id' => 'project42', '$sequence' => '42'], '42'],
        'projects.privateKey' => [['$id' => 'project42', '$sequence' => '42'], '42'],
        'schedules.data' => [['projectId' => 'project42', 'projectInternalId' => '42', 'resourceType' => 'function'], '42'],
        'schedules.data#execution' => [['projectId' => 'project42', 'projectInternalId' => '42', 'resourceType' => 'execution'], '42'],
        'schedules.data#message' => [['projectId' => 'project42', 'projectInternalId' => '42', 'resourceType' => 'message'], '42'],
        'schedules.data#monitor' => [['projectId' => 'project42', 'projectInternalId' => '42', 'resourceType' => 'monitor'], '42'],
        'schedules.data#organization monitor' => [['projectId' => '', 'projectInternalId' => null, 'resourceType' => 'monitor'], Owner::CONSOLE_PROJECT],
        'schedules.data#escalation' => [['projectId' => 'project42', 'projectInternalId' => '42', 'resourceType' => 'escalation'], '42'],
        'schedules.data#organization escalation' => [['projectId' => '', 'projectInternalId' => null, 'resourceType' => 'escalation'], Owner::CONSOLE_PROJECT],
        'keys.secret' => [['resourceType' => 'projects', 'resourceId' => 'project42', 'resourceInternalId' => '42'], '42'],
        'keys.secret#organization' => [['resourceType' => 'teams', 'resourceId' => 'team3', 'resourceInternalId' => '3'], Owner::CONSOLE_PROJECT],
        'keys.secret#account' => [['resourceType' => 'users', 'resourceId' => 'user5', 'resourceInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'transfers.secret' => [['resourceType' => 'projects', 'resourceId' => 'project42', 'resourceInternalId' => '42', 'senderType' => 'teams', 'senderInternalId' => '3'], '42'],
        'webhooks.httpPass' => [['projectId' => 'project42', 'projectInternalId' => '42'], '42'],
        'installations.personalAccessToken' => [['projectId' => 'project42', 'projectInternalId' => '42'], '42'],
        'installations.personalRefreshToken' => [['projectId' => 'project42', 'projectInternalId' => '42'], '42'],
        'platforms.integrity' => [['projectId' => 'project42', 'projectInternalId' => '42'], '42'],
        'users.password' => [['email' => 'admin@example.com'], Owner::CONSOLE_PROJECT],
        'users.mfaRecoveryCodes' => [['email' => 'admin@example.com'], Owner::CONSOLE_PROJECT],
        'tokens.secret' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'authenticators.data' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'challenges.token' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'challenges.code' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'challenges.passkey' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'challenges.qr' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'sessions.providerAccessToken' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'sessions.providerRefreshToken' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'sessions.secret' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'devices.secret' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'identities.providerAccessToken' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'identities.providerRefreshToken' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'identities.providerIdToken' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'identities.secrets' => [['userInternalId' => '5'], Owner::CONSOLE_PROJECT],
        'memberships.secret' => [['userInternalId' => '5', 'teamInternalId' => '3'], Owner::CONSOLE_PROJECT],
        'providers.credentials' => [['type' => 'email'], Owner::CONSOLE_PROJECT],
    ];

    private const array VARIABLES = ['_APP_DATABASE_SHARED_TABLES', '_APP_DATABASE_SHARED_NAMESPACE', self::MASTER_KEY];

    /** @var array<string, string|false> */
    private array $environment = [];

    private Group $pools;

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
            \putenv($name);
        }
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testTheConsoleIsTheConsoleProjectsInternalId(): void
    {
        $this->assertSame(Owner::CONSOLE_PROJECT, Config::getParam('console')['$sequence']);
    }

    public function testEveryEncryptedPlatformAttributeHasAnOwner(): void
    {
        $encrypted = self::encryptedAttributes('console');
        $listed = \array_values(\array_unique(\array_map(
            static fn (string $name): string => \explode('#', $name)[0],
            \array_keys(self::PLATFORM_OWNERS)
        )));
        \sort($encrypted);
        \sort($listed);

        $this->assertSame($encrypted, $listed, 'Each encrypted platform attribute needs an owning project in Owner::getPlatformProject() and a row in PLATFORM_OWNERS.');
    }

    public static function platformOwners(): \Iterator
    {
        foreach (self::PLATFORM_OWNERS as $name => [$row, $project]) {
            yield $name => [$name, $row, $project];
        }
    }

    /**
     * @param array<string, mixed> $row
     */
    #[DataProvider('platformOwners')]
    public function testAPlatformRowBelongsToTheProjectItNames(string $name, array $row, string $project): void
    {
        [$collection, $attribute] = \explode('.', \explode('#', $name)[0]);
        $platform = $this->factory()->platform();

        $this->assertSame($project, Owner::getProject($platform, $platform, $collection, new Document(['$collection' => $collection, ...$row])), $attribute);
    }

    public static function projectDatabases(): \Iterator
    {
        yield 'project, own tables' => [false, static fn (Factory $factory, Document $project): Database => $factory->project($project)];
        yield 'project, shared tables' => [true, static fn (Factory $factory, Document $project): Database => $factory->project($project)];
        yield 'legacy database, own tables' => [false, static fn (Factory $factory, Document $project): Database => $factory->tenant(new Document(['$id' => 'db1', '$sequence' => '1', 'type' => LEGACY]), $project)];
        yield 'legacy database, shared tables' => [true, static fn (Factory $factory, Document $project): Database => $factory->tenant(new Document(['$id' => 'db1', '$sequence' => '1', 'type' => LEGACY]), $project)];
        yield 'TablesDB database, own tables' => [false, static fn (Factory $factory, Document $project): Database => $factory->tenant(new Document(['$id' => 'db1', '$sequence' => '1', 'type' => TABLESDB]), $project)];
        yield 'TablesDB database, shared tables' => [true, static fn (Factory $factory, Document $project): Database => $factory->tenant(new Document(['$id' => 'db1', '$sequence' => '1', 'type' => TABLESDB]), $project)];
    }

    /**
     * Every encrypted attribute of a project's own collections, and a column a user
     * created with encryption, belongs to the project whose database holds it.
     *
     * @param callable(Factory, Document): Database $handle
     */
    #[DataProvider('projectDatabases')]
    public function testEveryEncryptedProjectAttributeBelongsToTheProjectOfItsDatabase(bool $sharedTables, callable $handle): void
    {
        if ($sharedTables) {
            \putenv('_APP_DATABASE_SHARED_TABLES=' . self::HOST);
        }

        $database = $handle($this->factory(), $this->project());
        $this->assertSame($sharedTables, $database->hasSharedTables());
        $this->assertFalse(Owner::isDedicated($database));

        $names = [...self::encryptedAttributes('projects'), 'database_1_collection_2.secret'];

        foreach ($names as $name) {
            [$collection, $attribute] = \explode('.', $name);
            $this->assertSame(self::PROJECT_INTERNAL_ID, $this->owner($database, $collection, new Document(['$collection' => $collection])), $name . '.' . $attribute);
        }
    }

    public function testARowCarryingItsOwnTenantBelongsToThatTenant(): void
    {
        \putenv('_APP_DATABASE_SHARED_TABLES=' . self::HOST);
        $database = $this->factory()->project($this->project())->setTenantPerDocument(true);

        $this->assertSame('9', $this->owner($database, 'users', new Document(['$collection' => 'users', '$tenant' => '9'])));
    }

    public function testARowWithoutItsOwnTenantHasNoProject(): void
    {
        \putenv('_APP_DATABASE_SHARED_TABLES=' . self::HOST);
        $database = $this->factory()->project($this->project())->setTenantPerDocument(true);

        $this->expectException(\RuntimeException::class);
        $this->owner($database, 'users', new Document(['$collection' => 'users']));
    }

    public function testASharedDatabaseWithoutATenantHasNoProject(): void
    {
        $database = $this->factory()->setup(self::HOST);
        $this->assertTrue($database->hasSharedTables());
        $this->assertNull($database->getTenant());

        $this->expectException(\RuntimeException::class);
        $this->owner($database, 'users', new Document());
    }

    public function testADatabaseWithoutANamespaceHasNoProject(): void
    {
        $database = (new Database(new ConnectedMemory(), new Cache(new MemoryCache())))->setNamespace('');

        $this->expectException(\RuntimeException::class);
        $this->owner($database, 'database_1_collection_2', new Document());
    }

    public function testAProjectNotYetStoredHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->owner($this->factory()->platform(), 'projects', new Document(['$id' => 'project42', '$collection' => 'projects']));
    }

    public function testAPlatformRowThatDoesNotNameItsProjectHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->owner($this->factory()->platform(), 'webhooks', new Document(['httpPass' => 'secret']));
    }

    public function testAKeyForAResourceOtherThanAProjectOrganizationOrAccountHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->owner($this->factory()->platform(), 'keys', new Document(['resourceType' => 'functions', 'resourceInternalId' => '3']));
    }

    public function testAProjectScheduleWithoutItsProjectHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->owner($this->factory()->platform(), 'schedules', new Document(['resourceType' => 'function', 'projectInternalId' => null]));
    }

    public function testAScheduleOfAnUnknownResourceHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->owner($this->factory()->platform(), 'schedules', new Document(['resourceType' => 'archive', 'projectInternalId' => '42']));
    }

    public function testABackupScheduleBelongsToTheProjectItsProjectIdNames(): void
    {
        \putenv(self::MASTER_KEY . '=' . \base64_encode(\random_bytes(32)));
        $platform = $this->factory()->platform();
        $project = $this->storedProject($platform, 'project42');

        // Cloud's backup schedules carry the project's ID but no internal ID
        $schedule = new Document(['resourceType' => 'backup', 'projectId' => 'project42', 'projectInternalId' => '']);
        $owner = Owner::getProject($platform, $platform, 'schedules', $schedule);
        $this->assertSame($project->getSequence(), $owner);

        $projectKeys = new Keys($platform, new Env());
        $projectKeys->create($project, 1);
        $cipher = new Cipher($projectKeys);
        $stored = \json_decode($cipher->encrypt('policy', $owner, 1), true);
        $this->assertSame($project->getSequence() . ':1', $stored['key']);
        $this->assertSame('policy', $cipher->decrypt($stored, $owner, 'schedules', 'data'));
    }

    /**
     * @return \Iterator<string, array{string, array<string, ?string>}>
     */
    public static function schedulesWithoutAnInternalId(): \Iterator
    {
        foreach ([SCHEDULE_RESOURCE_TYPE_FUNCTION, SCHEDULE_RESOURCE_TYPE_EXECUTION, SCHEDULE_RESOURCE_TYPE_MESSAGE] as $type) {
            yield "{$type}, missing" => [$type, []];
            yield "{$type}, null" => [$type, ['projectInternalId' => null]];
            yield "{$type}, empty" => [$type, ['projectInternalId' => '']];
        }
    }

    /**
     * @param array<string, ?string> $internalId
     */
    #[DataProvider('schedulesWithoutAnInternalId')]
    public function testAScheduleWithoutAnInternalIdBelongsToTheProjectItsProjectIdNames(string $type, array $internalId): void
    {
        $platform = $this->factory()->platform();
        $project = $this->storedProject($platform, 'project42');
        $schedule = fn (string $projectId): Document => new Document(['resourceType' => $type, 'projectId' => $projectId, ...$internalId]);

        $this->assertSame($project->getSequence(), Owner::getProject($platform, $platform, 'schedules', $schedule('project42')));

        // The project was deleted, or the row names none
        foreach (['deleted', ''] as $projectId) {
            try {
                $owner = Owner::getProject($platform, $platform, 'schedules', $schedule($projectId));
                $this->fail("A schedule of project '{$projectId}' resolved to '{$owner}'.");
            } catch (\RuntimeException $exception) {
                $this->assertStringContainsString("collection 'schedules'", $exception->getMessage());
            }
        }
    }

    public function testAScheduleWithAnInternalIdKeepsIt(): void
    {
        $platform = $this->factory()->platform();
        $this->storedProject($platform, 'project42');

        foreach ([SCHEDULE_RESOURCE_TYPE_FUNCTION, SCHEDULE_RESOURCE_TYPE_EXECUTION, SCHEDULE_RESOURCE_TYPE_MESSAGE] as $type) {
            $schedule = new Document(['resourceType' => $type, 'projectId' => 'project42', 'projectInternalId' => '7']);
            $this->assertSame('7', Owner::getProject($platform, $platform, 'schedules', $schedule));
        }
    }

    public function testABackupScheduleInTheCallersTransactionReadsOnItsConnection(): void
    {
        $factory = $this->factory(timeout: 0.0);
        $platform = $factory->platform();
        $project = $this->storedProject($platform, 'project42');
        $schedule = new Document(['resourceType' => 'backup', 'projectId' => 'project42', 'projectInternalId' => '']);
        $platform->purgeCachedDocument('projects', 'project42');

        // The transaction holds the platform pool's only connection: a borrow would fail at once
        $owner = $platform->withTransaction(fn () => Owner::getProject($factory->platform(), $platform, 'schedules', $schedule));

        $this->assertSame($project->getSequence(), $owner);
    }

    public function testABackupScheduleOfAMissingProjectHasNoProject(): void
    {
        $platform = $this->factory()->platform();
        $this->storedProject($platform, 'project42');

        foreach (['missing', ''] as $projectId) {
            try {
                $owner = Owner::getProject($platform, $platform, 'schedules', new Document(['resourceType' => 'backup', 'projectId' => $projectId, 'projectInternalId' => '']));
                $this->fail("A backup schedule of project '{$projectId}' resolved to '{$owner}'.");
            } catch (\RuntimeException $exception) {
                $this->assertStringContainsString("collection 'schedules'", $exception->getMessage());
            }
        }
    }

    /**
     * The platform rows Rust's get_project() runs too (tests/resources/encryption/platform-owners.json).
     */
    public static function platformOwnerCases(): \Iterator
    {
        $fixture = \json_decode((string) \file_get_contents(self::PLATFORM_OWNER_CASES), true);
        foreach ($fixture['cases'] as $case) {
            yield $case['name'] => [$case['collection'], $case['document'], $case['owner']];
        }
    }

    /**
     * @param array<string, mixed> $row
     */
    #[DataProvider('platformOwnerCases')]
    public function testAPlatformRowBelongsToTheProjectRustNamesToo(string $collection, array $row, ?string $owner): void
    {
        $platform = $this->factory()->platform();
        $this->storedProject($platform, 'project42', '42');

        if ($owner === null) {
            $this->expectExceptionObject(new \RuntimeException("No owning project for encrypted values of collection '{$collection}'."));
        }

        $this->assertSame($owner, Owner::getProject($platform, $platform, $collection, new Document($row)));
    }

    public function testATransferOfAResourceOtherThanAProjectHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->owner($this->factory()->platform(), 'transfers', new Document(['resourceType' => 'teams', 'resourceInternalId' => '3']));
    }

    public function testThePlatformIsNeverDedicated(): void
    {
        $platform = $this->factory()->platform();

        $this->assertNotSame('', $platform->getNamespace());
        $this->assertFalse(Owner::isDedicated($platform));
    }

    public function testADedicatedDatabaseIsToldApartFromAnUnknownOwner(): void
    {
        $dedicated = (new Database(new ConnectedMemory(), new Cache(new MemoryCache())))->setNamespace('');
        $this->assertTrue(Owner::isDedicated($dedicated));

        \putenv('_APP_DATABASE_SHARED_TABLES=' . self::HOST);
        $this->assertFalse(Owner::isDedicated($this->factory()->setup(self::HOST)));
    }

    /**
     * Cloud's platform collections with encrypted attributes, which CE's schema does not have.
     */
    public static function cloudConsoleCollections(): \Iterator
    {
        foreach (['ssoProviders', 'appKeys', 'paymentMethods', 'billingInvoices_v2'] as $collection) {
            yield $collection => [$collection];
        }
    }

    #[DataProvider('cloudConsoleCollections')]
    public function testACloudPlatformCollectionBelongsToTheConsole(string $collection): void
    {
        $this->assertSame(Owner::CONSOLE_PROJECT, $this->owner($this->factory()->platform(), $collection, new Document(['teamInternalId' => '3', 'projectInternalId' => '42'])));
    }

    /**
     * Owner runs inside the caller's transaction, which may hold its pool's only connection, so it borrows none:
     * a borrow from these pools of one, each holding its connection, fails at once.
     */
    public function testOwnerBorrowsNoConnection(): void
    {
        $factory = $this->factory(timeout: 0.0);
        $shared = $factory->setup(self::HOST)->setTenant(42);

        $this->pools->get('console')->use(fn () => $this->pools->get(self::HOST)->use(function () use ($factory, $shared): void {
            // A fresh platform handle, as a filter builds, for a row on the caller's platform handle
            $this->assertSame('42', Owner::getProject($factory->platform(), $factory->platform(), 'webhooks', new Document(['projectInternalId' => '42'])));
            $this->assertSame(self::PROJECT_INTERNAL_ID, Owner::getProject($factory->platform(), $factory->project($this->project()), 'webhooks', new Document()));
            $this->assertSame('42', Owner::getProject($factory->platform(), $shared, 'webhooks', new Document()));
            $this->assertTrue(Owner::isPlatform($factory->platform(), $factory->platform()));
            $this->assertFalse(Owner::isPlatform($factory->platform(), $factory->project($this->project())));
        }));
    }

    public function testAPlatformCollectionWithoutAnOwnerHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->owner($this->factory()->platform(), 'certificates', new Document(['projectInternalId' => '42']));
    }

    public function testAProjectRowIsAProjectsOwnRowOnly(): void
    {
        $row = new Document(['$id' => 'project42', '$sequence' => '42']);

        $this->assertTrue(Owner::isProjectRow('projects', $row));
        $this->assertTrue(Owner::isProjectRow('projects', $row, '42'));
        $this->assertFalse(Owner::isProjectRow('projects', $row, '4'));
        $this->assertFalse(Owner::isProjectRow('webhooks', $row, '42'));
        $this->assertFalse(Owner::isProjectRow('', $row));
    }

    public function testAProjectRowIsUnkeyedUntilItHasAnInternalIdAndAVersion(): void
    {
        $this->assertTrue(Owner::isUnkeyedProjectRow('projects', new Document(['$id' => 'new', 'encryptionKeyVersion' => 1])));
        $this->assertTrue(Owner::isUnkeyedProjectRow('projects', new Document(['$id' => 'old', '$sequence' => '42'])));
        $this->assertTrue(Owner::isUnkeyedProjectRow('projects', new Document(['$id' => 'old', '$sequence' => '42', 'encryptionKeyVersion' => 0])));
        $this->assertFalse(Owner::isUnkeyedProjectRow('projects', new Document(['$id' => 'keyed', '$sequence' => '42', 'encryptionKeyVersion' => 1])));
        $this->assertFalse(Owner::isUnkeyedProjectRow('webhooks', new Document(['$id' => 'new'])));
        // A bulk update's document, which has no $id
        $this->assertFalse(Owner::isUnkeyedProjectRow('projects', new Document(['smtp' => []])));
    }

    public function testAProjectsValueNeedsNoCollection(): void
    {
        // The document of a bulk update names no collection
        $this->assertSame(self::PROJECT_INTERNAL_ID, $this->owner($this->factory()->project($this->project()), '', new Document()));
    }

    public function testAPlatformValueWithoutACollectionHasNoProject(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('No owning project');
        $this->owner($this->factory()->platform(), '', new Document(['projectInternalId' => '42']));
    }

    /**
     * Encrypted attributes of one section of app/config/collections.php, as `collection.attribute`.
     * Read from this repository's own config files, not the merged runtime config, which in
     * an image that extends it also holds collections its own Factory owns.
     *
     * @return list<string>
     */
    private static function encryptedAttributes(string $section): array
    {
        $names = [];
        $collections = include __DIR__ . '/../../../../app/config/collections.php';

        foreach ($collections[$section] ?? [] as $id => $collection) {
            foreach ($collection['attributes'] ?? [] as $attribute) {
                if (\in_array('encrypt', $attribute->filters, true)) {
                    $names[] = $id . '.' . $attribute->key;
                }
            }
        }

        return $names;
    }

    private function owner(Database $database, string $collection, Document $document): string
    {
        return Owner::getProject($this->factory()->platform(), $database, $collection, $document);
    }

    private function factory(float $timeout = 1.0): Factory
    {
        $this->pools = new Group();

        foreach (['console', self::HOST] as $name) {
            $connection = (new ConnectedMemory())->setHostname($name);
            $this->pools->add(new Pool(new Stack(), $name, 1, static fn (): Adapter => $connection, $timeout));
        }

        return new Factory($this->pools, new Cache(new MemoryCache()), new Authorization());
    }

    /**
     * A project stored in the platform database, with the platform's `projects` and `projectKeys` collections.
     */
    private function storedProject(Database $platform, string $id, ?string $sequence = null): Document
    {
        $platform->create();
        // CE's own schema, not the merged Config an extending image adds to
        $schema = (static fn (): array => include __DIR__ . '/../../../../app/config/collections.php')()['console']['projectKeys'];
        $platform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));
        $platform->createCollection(Collection::create(id: 'projects'));

        $project = new Document(['$id' => $id]);
        if ($sequence !== null) {
            $project->setAttribute('$sequence', $sequence);
        }

        return $platform->getAuthorization()->skip(fn () => $platform->createDocument('projects', $project));
    }

    private function project(): Document
    {
        return new Document([
            '$id' => 'project7',
            '$sequence' => self::PROJECT_INTERNAL_ID,
            'database' => 'mysql://' . self::HOST,
        ]);
    }
}
