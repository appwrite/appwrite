<?php

declare(strict_types=1);

namespace Tests\Unit\Database;

use Appwrite\Database\Bootstrap;
use Appwrite\Database\Factory;
use PDO;
use PHPUnit\Framework\TestCase;
use Utopia\Audit\Adapter\Database as AuditDatabase;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Index;
use Utopia\Database\Validator\Authorization;

final class BootstrapTest extends TestCase
{
    private const array CARRIED = ['databases', 'users'];

    private const string AUDIT = AuditDatabase::COLLECTION;

    public function testAFreshHostMissesEveryGlobalCollectionAndRunCreatesThem(): void
    {
        $database = $this->database();
        $bootstrap = new Bootstrap($this->collections());
        $expected = [...self::CARRIED, self::AUDIT];

        $this->assertSame($expected, $bootstrap->missing($database));
        $this->assertSame($expected, $bootstrap->run($database));
        $this->assertSame([], $bootstrap->missing($database));

        foreach ($expected as $collection) {
            $metadata = $database->findCollection($collection);
            $this->assertInstanceOf(Collection::class, $metadata, "{$collection} must exist after the bootstrap");
            $this->assertNull($metadata->getTenant(), "{$collection} must be global, not owned by a tenant");
            $this->assertTrue($database->collectionExists($collection), "{$collection} must have a table after the bootstrap");
        }
    }

    public function testWithoutAuditTheAuditCollectionIsLeftOut(): void
    {
        $database = $this->database();
        $bootstrap = new Bootstrap($this->collections());

        $this->assertSame(self::CARRIED, $bootstrap->missing($database, audit: false));
        $this->assertSame(self::CARRIED, $bootstrap->run($database, audit: false));
        $this->assertNull($database->findCollection(self::AUDIT));
        $this->assertSame([self::AUDIT], $bootstrap->missing($database));
    }

    public function testRunningAgainCreatesNothing(): void
    {
        $database = $this->database();
        $bootstrap = new Bootstrap($this->collections());

        $bootstrap->run($database);

        $this->assertSame([], $bootstrap->run($database));
        $this->assertSame([], $bootstrap->missing($database));
    }

    public function testOnlyTheMissingCollectionsAreCreated(): void
    {
        $database = $this->database();
        (new Bootstrap(\array_intersect_key($this->collections(), ['users' => true])))->run($database, audit: false);

        $bootstrap = new Bootstrap($this->collections());

        $this->assertSame(['databases'], $bootstrap->missing($database, audit: false));
        $this->assertSame(['databases'], $bootstrap->run($database, audit: false));
    }

    public function testACollectionThatIsNotProjectMetadataIsLeftOut(): void
    {
        $database = $this->database();
        $bootstrap = new Bootstrap($this->collections() + ['files' => ['$collection' => 'buckets', 'attributes' => [], 'indexes' => []]]);

        $this->assertSame(self::CARRIED, $bootstrap->run($database, audit: false));
        $this->assertNull($database->findCollection('files'));
    }

    public function testAHostBehindTheProjectSchemaGetsTheAttributesAndIndexesItLacks(): void
    {
        $database = $this->database();
        $older = $this->collections();
        $older['users']['attributes'] = \array_values(\array_filter($older['users']['attributes'], static fn (Attribute $attribute): bool => $attribute->key !== 'accessedAt'));
        $older['users']['indexes'] = \array_values(\array_filter($older['users']['indexes'], static fn (Index $index): bool => $index->key !== '_key_accessedAt'));
        (new Bootstrap($older))->run($database, audit: false);

        $bootstrap = new Bootstrap($this->collections());

        $this->assertSame(['users.accessedAt', 'users._key_accessedAt'], $bootstrap->missing($database, audit: false));
        $this->assertSame(['users.accessedAt', 'users._key_accessedAt'], $bootstrap->run($database, audit: false));
        $this->assertSame([], $bootstrap->missing($database, audit: false));
    }

    public function testATableWhoseDefinitionOutlivedItIsRestored(): void
    {
        $database = $this->database();
        $bootstrap = new Bootstrap($this->collections());
        $bootstrap->run($database, audit: false);

        $database->getAdapter()->deleteCollection('users');

        $this->assertSame(['users table'], $bootstrap->missing($database, audit: false));
        $this->assertSame(['users table'], $bootstrap->run($database, audit: false));
        $this->assertTrue($database->collectionExists('users'));
        $this->assertSame([], $bootstrap->missing($database, audit: false));
    }

    /**
     * Deleting a project drops every metadata collection outside Factory::projectGlobalCollections(),
     * so a global collection missing from that list would be dropped for every tenant on the host.
     */
    public function testEveryGlobalCollectionIsKeptWhenAProjectIsDeleted(): void
    {
        $bootstrap = new Bootstrap(Config::getParam('collections', [])['projects']);
        $kept = Factory::projectGlobalCollections();

        foreach ($bootstrap->missing($this->database()) as $collection) {
            $this->assertContains($collection, $kept, "{$collection} is created by the bootstrap but is not a global collection, so deleting a project drops it");
        }
    }

    /**
     * @return array<string, array<string, mixed>>
     */
    private function collections(): array
    {
        $projects = Config::getParam('collections', [])['projects'];

        return \array_intersect_key($projects, \array_flip(self::CARRIED));
    }

    private function database(): Database
    {
        $connection = new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]);

        return (new Database(new SQLite($connection), new Cache(new None())))
            ->setAuthorization(new Authorization())
            ->setDatabase('appwrite')
            ->setNamespace(Factory::PROJECT_NAMESPACE)
            ->setSharedTables(true)
            ->setTenant(null);
    }
}
