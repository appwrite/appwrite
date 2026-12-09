<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Drop;
use Appwrite\Database\Migration\Purge;
use Appwrite\Database\Migration\Verbatim;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

/**
 * Two projects are mid-move onto the same shared tables and share every uid. Purging
 * one restarts its move from nothing; the other tenant and the global system tables
 * every tenant reads must come through untouched.
 */
#[Group('relocation')]
final class PurgeTest extends TestCase
{
    private const array SYSTEM_ROWS = [
        'databases' => 'main',
        'buckets' => 'files',
        'transactions' => 'transaction',
    ];

    private const string ORPHAN_DATABASE = 'database_90';

    private const string ORPHAN_COLLECTION = 'database_90_collection_91';

    private const string ORPHAN_BUCKET = 'bucket_92';

    private const string JUNCTION = '_501_502';

    private const string TENANTLESS = 'database_77';

    private Fixture $fixture;

    private Verbatim $seven;

    private Verbatim $eight;

    /**
     * @var list<string>
     */
    private array $sevenTables;

    /**
     * @var list<string>
     */
    private array $eightTables;

    /**
     * @var list<string>
     */
    private array $globals;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();
        $this->table($this->fixture->shared(), self::TENANTLESS);
        $this->globals = $this->globals();

        $this->seven = $this->fixture->destination($this->fixture->project('7'));
        $this->eight = $this->fixture->destination($this->fixture->project('8'));

        $this->sevenTables = [...$this->moved($this->seven), self::JUNCTION, self::ORPHAN_DATABASE, self::ORPHAN_COLLECTION, self::ORPHAN_BUCKET];
        $this->table($this->seven, self::JUNCTION);
        $this->table($this->seven, self::ORPHAN_DATABASE);
        $this->table($this->seven, self::ORPHAN_COLLECTION);
        $this->table($this->seven, self::ORPHAN_BUCKET);

        $this->eightTables = $this->moved($this->eight);
    }

    public function testPurgeRemovesTheTenantsTablesAndRowsAndNothingElse(): void
    {
        $this->assertContains('users', $this->globals, 'The shared namespace must hold its global system tables');
        $this->assertContains(self::TENANTLESS, $this->globals, "A tenant handle reads a tenantless table shaped like a database table, which is never the tenant's");

        $this->purge();

        foreach ($this->sevenTables as $table) {
            $this->assertFalse($this->seven->collectionExists($table), "Tenant 7's table {$table} must be dropped");
            $this->assertSame('', $this->metadata($this->seven, $table)->getId(), "Tenant 7's _metadata row for {$table} must be deleted");
        }

        foreach (self::SYSTEM_ROWS as $collection => $id) {
            $this->assertSame([], $this->fixture->find($this->seven, $collection), "Tenant 7's {$collection} rows must be deleted");
        }

        $this->assertEightIsIntact();
        $this->assertGlobalIsIntact();
    }

    public function testPurgeRemovesOrphanTablesNoRowNames(): void
    {
        $this->assertTrue($this->seven->collectionExists(self::ORPHAN_COLLECTION), 'The fixture must hold a table no databases row names');

        $this->purge();

        foreach ([self::ORPHAN_DATABASE, self::ORPHAN_COLLECTION, self::ORPHAN_BUCKET, self::JUNCTION] as $table) {
            $this->assertFalse($this->seven->collectionExists($table), "The orphan {$table} must be dropped");
            $this->assertSame('', $this->metadata($this->seven, $table)->getId());
        }
    }

    public function testPurgeFinishesAnInterruptedPurge(): void
    {
        $interrupted = $this->sevenTables[1];
        Drop::table($this->seven, $interrupted);
        $this->assertSame($interrupted, $this->metadata($this->seven, $interrupted)->getId(), 'The interrupted purge must leave the _metadata row of a dropped table');

        $this->purge();

        $this->assertSame('', $this->metadata($this->seven, $interrupted)->getId());
        foreach ($this->sevenTables as $table) {
            $this->assertFalse($this->seven->collectionExists($table));
        }
        $this->assertEightIsIntact();
    }

    public function testARepeatedPurgeChangesNothing(): void
    {
        $this->purge();
        $this->purge();

        $this->assertEightIsIntact();
        $this->assertGlobalIsIntact();
    }

    public function testPurgeRefusesAHandleOfAnotherTenant(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        try {
            (new Purge(Fixture::system()))->run($this->eight, '7');
        } finally {
            $this->assertEightIsIntact();
            $this->assertTrue($this->seven->collectionExists($this->sevenTables[0]));
        }
    }

    public function testPurgeRefusesTheTenantlessHandle(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        try {
            (new Purge(Fixture::system()))->run($this->fixture->shared(), '7');
        } finally {
            $this->assertGlobalIsIntact();
        }
    }

    private function purge(): void
    {
        (new Purge(Fixture::system()))->run($this->seven, '7');
    }

    /**
     * Writes what a move of the tenant would have written so far: its system rows, and
     * a database with a collection holding a row and a bucket, each table named by the
     * sequence of the row that owns it.
     *
     * @return list<string> the tables written
     */
    private function moved(Verbatim $destination): array
    {
        $rows = [];
        foreach (self::SYSTEM_ROWS as $collection => $id) {
            $rows[$collection] = $this->fixture->create($destination, $collection, ['$id' => $id, 'name' => $id]);
        }

        $database = 'database_' . $rows['databases']->getSequence();
        $collection = $database . '_collection_' . $rows['databases']->getSequence();
        $bucket = 'bucket_' . $rows['buckets']->getSequence();

        $this->table($destination, $database);
        $this->table($destination, $collection);
        $this->table($destination, $bucket);

        $this->fixture->create($destination, $collection, ['$id' => 'row', 'title' => (string) $destination->getTenant()]);

        return [$collection, $database, $bucket];
    }

    private function table(Database $destination, string $id): void
    {
        $destination->createCollection(Collection::create(
            id: $id,
            attributes: [Attribute::string(key: 'title', size: 64)],
        ));
    }

    private function metadata(Database $database, string $id): Document
    {
        return $this->fixture->read($database, Database::METADATA, $id);
    }

    /**
     * @return list<string> the collections whose `_metadata` row has no tenant
     */
    private function globals(): array
    {
        $ids = [];
        foreach ($this->fixture->find($this->fixture->shared(), Database::METADATA, [Query::limit(1000)]) as $metadata) {
            if ($metadata->getTenant() === null) {
                $ids[] = $metadata->getId();
            }
        }
        \sort($ids);

        return $ids;
    }

    private function assertEightIsIntact(): void
    {
        foreach ($this->eightTables as $table) {
            $this->assertTrue($this->eight->collectionExists($table), "Tenant 8's table {$table} must survive");
            $this->assertSame('8', (string) $this->metadata($this->eight, $table)->getTenant(), "Tenant 8's _metadata row for {$table} must survive");
        }

        $this->assertSame('8', $this->fixture->read($this->eight, $this->eightTables[0], 'row')->getAttribute('title'), "Tenant 8's rows must survive");

        foreach (self::SYSTEM_ROWS as $collection => $id) {
            $rows = $this->fixture->find($this->eight, $collection);
            $this->assertCount(1, $rows, "Tenant 8's {$collection} rows must survive");
            $this->assertSame($id, $rows[0]->getId());
        }
    }

    private function assertGlobalIsIntact(): void
    {
        $this->assertSame($this->globals, $this->globals(), 'Every global _metadata row must survive');

        foreach ($this->globals as $collection) {
            $this->assertTrue($this->fixture->shared()->collectionExists($collection), "The global table {$collection} must survive");
        }
    }
}
