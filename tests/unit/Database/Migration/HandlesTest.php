<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Factory;
use Appwrite\Database\Migration\Verbatim;
use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Utopia\Database\Documents\User;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Hook\Permissions;
use Utopia\Database\Hook\Tenancy;
use Utopia\Database\Hook\Write;

#[Group('relocation')]
final class HandlesTest extends TestCase
{
    private Fixture $fixture;

    private Document $project;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();
        $this->project = new Document(['$id' => 'project-7', '$sequence' => '7', 'database' => Fixture::MAIN]);
    }

    public function testTheSourceIsTheProjectsLegacyDedicatedNamespace(): void
    {
        $source = $this->fixture->handles->source($this->project, Fixture::MAIN);

        $this->assertNotInstanceOf(Verbatim::class, $source);
        $this->assertFalse($source->hasSharedTables());
        $this->assertNull($source->getTenant());
        $this->assertSame('_7', $source->getNamespace());
        $this->assertSame([Permissions::class], $this->writeHooks($source));
        $this->assertWritesRowsAsGiven($source);
    }

    public function testTheDestinationIsTheProjectsTenantOfTheSharedNamespace(): void
    {
        $destination = $this->fixture->handles->destination($this->project, Fixture::VECTORS, Fixture::NAMESPACE);

        $this->assertInstanceOf(Verbatim::class, $destination);
        $this->assertTrue($destination->hasSharedTables());
        $this->assertSame('7', (string) $destination->getTenant());
        $this->assertSame(Fixture::NAMESPACE, $destination->getNamespace());
        $this->assertSame(Factory::projectGlobalCollections(), $destination->getGlobalCollections());
        $this->assertSame([Permissions::class, Tenancy::class], $this->writeHooks($destination));
        $this->assertWritesRowsAsGiven($destination);
    }

    public function testTheSetupHandleIsTheSharedNamespaceWithoutATenant(): void
    {
        $setup = $this->fixture->handles->setup(Fixture::MAIN, Fixture::NAMESPACE);

        $this->assertNotInstanceOf(Verbatim::class, $setup);
        $this->assertTrue($setup->hasSharedTables());
        $this->assertNull($setup->getTenant());
        $this->assertSame(Fixture::NAMESPACE, $setup->getNamespace());
        $this->assertSame([Permissions::class], $this->writeHooks($setup));
        $this->assertWritesRowsAsGiven($setup);
    }

    public function testATableTheDestinationCreatesBelongsToTheProjectsTenant(): void
    {
        $this->fixture->shared(system: false);
        $destination = $this->fixture->destination($this->project);
        $other = $this->fixture->destination(new Document(['$id' => 'project-8', '$sequence' => '8']));

        $destination->createCollection(Collection::create(id: 'orders', attributes: [Attribute::string('item', 64)]));

        $metadata = $this->fixture->read($destination, Database::METADATA, 'orders');

        $this->assertSame('7', (string) $metadata->getTenant(), 'A table created for a project must carry its tenant, or every other project could see and drop it');
        $this->assertSame('', $this->fixture->read($other, Database::METADATA, 'orders')->getId(), 'Another tenant must not see the table');
    }

    public function testTheSourceAndDestinationReachTheirOwnHosts(): void
    {
        $source = $this->fixture->handles->source($this->project, Fixture::VECTORS);
        $destination = $this->fixture->handles->destination($this->project, Fixture::MAIN, Fixture::NAMESPACE);

        $this->assertSame(Fixture::VECTORS, $this->hostname($source));
        $this->assertSame(Fixture::MAIN, $this->hostname($destination));
    }

    public function testAMongoHostKeepsItsDataInTheDatabaseItsDsnNames(): void
    {
        $this->assertSame(APP_DATABASE, $this->fixture->handles->source($this->project, Fixture::VECTORS)->getDatabase());

        Config::setParam('mongodb-databases', [Fixture::VECTORS => 'documents']);

        try {
            $this->assertSame('documents', $this->fixture->handles->source($this->project, Fixture::VECTORS)->getDatabase());
            $this->assertSame('documents', $this->fixture->handles->destination($this->project, Fixture::VECTORS, Fixture::NAMESPACE)->getDatabase());
            $this->assertSame('documents', $this->fixture->handles->setup(Fixture::VECTORS, Fixture::NAMESPACE)->getDatabase());
            $this->assertSame(APP_DATABASE, $this->fixture->handles->source($this->project, Fixture::MAIN)->getDatabase(), 'Only the host the map names keeps its own database');

            Config::setParam('mongodb-databases', [Fixture::VECTORS => '0']);
            $this->assertSame('0', $this->fixture->handles->source($this->project, Fixture::VECTORS)->getDatabase());
        } finally {
            Config::setParam('mongodb-databases', []);
        }
    }

    private function assertWritesRowsAsGiven(Database $database): void
    {
        $this->assertFalse($database->isValidating(), 'A move writes rows as the source holds them, so it validates nothing');
        $this->assertTrue($database->isPreservingDates(), 'A move keeps the source dates');
        $this->assertTrue($database->isDroppingUnknownAttributes(), 'A move drops values for columns the destination no longer declares');
        $this->assertSame(User::class, $database->getDocumentType('users'));
        $this->assertSame(Project::class, $database->getDocumentType('projects'));
        $this->assertNull(
            (new \ReflectionProperty(Database::class, 'relationshipHook'))->getValue($database),
            'A move copies relationship columns and junction rows as they are, so no handle carries the relationships hook',
        );
        $this->assertSame(
            [],
            (new \ReflectionProperty(Database::class, 'nestedHooks'))->getValue($database),
            'No handle carries the unique id hook: a copied row keeps the id its source holds',
        );
    }

    private function hostname(Database $database): string
    {
        $adapter = $database->getAdapter();

        $this->assertInstanceOf(DatabasePool::class, $adapter);

        return $adapter->hostname();
    }

    /**
     * @return list<class-string<Write>>
     */
    private function writeHooks(Database $database): array
    {
        return \array_map(static fn (Write $hook): string => $hook::class, $database->getAdapter()->getWriteHooks());
    }
}
