<?php

declare(strict_types=1);

namespace Tests\Unit\Database;

use Appwrite\Database\Factory;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\Feature\Schemaless;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;

require_once __DIR__ . '/../../../src/Appwrite/Platform/Modules/Databases/Constants.php';

final class FactoryTenantTest extends TestCase
{
    private const string VARIABLE = '_APP_DATABASE_SHARED_NAMESPACE';

    private string|false $namespace = false;

    protected function setUp(): void
    {
        $this->namespace = \getenv(self::VARIABLE);
        \putenv(self::VARIABLE);
    }

    protected function tearDown(): void
    {
        \putenv($this->namespace === false ? self::VARIABLE : self::VARIABLE . '=' . $this->namespace);
    }

    public static function databaseTypes(): \Iterator
    {
        yield 'legacy' => [LEGACY];
        yield 'tablesdb' => [TABLESDB];
        yield 'documentsdb' => [DOCUMENTSDB];
        yield 'vectorsdb' => [VECTORSDB];
    }

    #[DataProvider('databaseTypes')]
    public function testATenantDatabaseOnAnAdapterWithAFixedSchemaIsBuilt(string $type): void
    {
        $database = $this->factory(new ConnectedMemory())->tenant($this->databaseDocument($type), $this->project());

        $this->assertFalse($database->getAdapter()->hasFeature(Schemaless::class));
    }

    public static function schemalessTypes(): \Iterator
    {
        yield 'legacy' => [LEGACY, false];
        yield 'tablesdb' => [TABLESDB, false];
        yield 'documentsdb' => [DOCUMENTSDB, true];
        yield 'vectorsdb' => [VECTORSDB, false];
    }

    #[DataProvider('schemalessTypes')]
    public function testOnlyADocumentsDatabaseIsSchemaless(string $type, bool $schemaless): void
    {
        $connection = new class () extends ConnectedMemory implements Schemaless {
            private bool $schemaless = false;

            #[\Override]
            public function setSchemaless(bool $schemaless): static
            {
                $this->schemaless = $schemaless;

                return $this;
            }

            #[\Override]
            public function isSchemaless(): bool
            {
                return $this->schemaless;
            }
        };

        $database = $this->factory($connection)->tenant($this->databaseDocument($type), $this->project());
        $database->exists();

        $this->assertSame($schemaless, $connection->isSchemaless());
    }

    public function testAProjectDatabaseSharesTablesUnderTheProjectSequence(): void
    {
        $this->assertShared($this->factory(new ConnectedMemory())->project($this->project()));
    }

    #[DataProvider('databaseTypes')]
    public function testATenantDatabaseSharesTablesUnderTheProjectSequence(string $type): void
    {
        $this->assertShared($this->factory(new ConnectedMemory())->tenant($this->databaseDocument($type), $this->project()));
    }

    public function testTheNamespaceComesFromTheProjectDsn(): void
    {
        $factory = $this->factory(new ConnectedMemory());
        $project = $this->project('mysql://database_db_main?namespace=custom');

        $this->assertSame('custom', $factory->project($project)->getNamespace());
        $this->assertSame('custom', $factory->tenant($this->databaseDocument(TABLESDB), $project)->getNamespace());
    }

    public function testATenantDatabaseTakesTheNamespaceOfItsOwnDsn(): void
    {
        $database = $this->factory(new ConnectedMemory())->tenant(
            $this->databaseDocument(DOCUMENTSDB, 'mongodb://database_db_main?namespace=documents'),
            $this->project(),
        );

        $this->assertSame('documents', $database->getNamespace());
    }

    public static function bareHostDsns(): \Iterator
    {
        yield 'host' => ['database_db_main'];
        yield 'scheme and host' => ['mysql://database_db_main'];
    }

    #[DataProvider('bareHostDsns')]
    public function testABareHostDsnResolvesToTheEmptyNamespace(string $dsn): void
    {
        $factory = $this->factory(new ConnectedMemory());
        $project = $this->project($dsn);

        $this->assertSame('', $factory->project($project)->getNamespace());
        $this->assertSame('', $factory->tenant($this->databaseDocument(TABLESDB), $project)->getNamespace());
    }

    public function testATenantDatabaseNeverBorrowsTheNamespaceOfTheProjectDsn(): void
    {
        $database = $this->factory(new ConnectedMemory())->tenant(
            $this->databaseDocument(TABLESDB, 'mysql://database_db_main'),
            $this->project(),
        );

        $this->assertSame('', $database->getNamespace());
    }

    public function testTheProjectNamespaceDefaultsToProjects(): void
    {
        $this->assertSame('_projects', Factory::PROJECT_NAMESPACE);
        $this->assertSame(Factory::PROJECT_NAMESPACE, Factory::projectNamespace());
    }

    public function testTheProjectNamespaceIsReadFromTheEnvironment(): void
    {
        \putenv(self::VARIABLE . '=custom');

        $this->assertSame('custom', Factory::projectNamespace());
        $this->assertSame('custom', $this->factory(new ConnectedMemory())->setup('database_db_main')->getNamespace());
    }

    public function testTheProjectDsnNamesTheSchemeDatabaseAndNamespace(): void
    {
        $this->assertSame(
            'appwrite://database_db_main?database=appwrite&namespace=_projects',
            Factory::projectDsn('database_db_main'),
        );
    }

    public function testSetupSharesTablesWithoutATenantInTheProjectNamespace(): void
    {
        $database = $this->factory(new ConnectedMemory())->setup('database_db_main');

        $this->assertTrue($database->hasSharedTables());
        $this->assertNull($database->getTenant());
        $this->assertSame(Factory::PROJECT_NAMESPACE, $database->getNamespace());
    }

    public function testTheProjectGlobalCollectionsIncludeTheAuditCollection(): void
    {
        $this->assertContains('audit', Factory::projectGlobalCollections());
    }

    private function assertShared(Database $database): void
    {
        $this->assertTrue($database->hasSharedTables());
        $this->assertSame(7, $database->getTenant());
        $this->assertSame(Factory::PROJECT_NAMESPACE, $database->getNamespace());
        $this->assertSame(Factory::projectGlobalCollections(), $database->getGlobalCollections());
    }

    private function factory(Adapter $connection): Factory
    {
        $pools = new Group();
        $pools->add(new Pool(new Stack(), 'database_db_main', 1, static fn (): Adapter => $connection, 1.0));

        return new Factory($pools, new Cache(new MemoryCache()), new Authorization());
    }

    private function databaseDocument(string $type, string $dsn = ''): Document
    {
        return new Document(['$id' => 'database1', '$sequence' => '1', 'type' => $type, 'database' => $dsn]);
    }

    private function project(string $dsn = 'mysql://database_db_main?namespace=' . Factory::PROJECT_NAMESPACE): Document
    {
        return new Document([
            '$id' => 'project-1',
            '$sequence' => '7',
            'database' => $dsn,
        ]);
    }
}
