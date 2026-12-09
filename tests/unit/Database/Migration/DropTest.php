<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Drop;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Once a project lives on the shared tables, its legacy `_{sequence}` namespace goes: every
 * table its `_metadata` lists, then `_metadata` last, so a drop cut short resumes from
 * the list. Another project's namespace on the same host stays.
 */
final class DropTest extends TestCase
{
    private const string COLLECTION = 'database_1_collection_1';

    private Fixture $fixture;

    private Document $seven;

    private Database $source;

    private Database $neighbour;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();

        $this->seven = $this->fixture->project('7');
        $this->source = $this->fixture->legacy($this->seven);
        $this->neighbour = $this->fixture->legacy($this->fixture->project('8'));

        $this->source->createCollection(Collection::create(
            id: self::COLLECTION,
            attributes: [Attribute::string(key: 'title', size: 64)],
        ));
        $this->fixture->create($this->source, self::COLLECTION, ['$id' => 'row', 'title' => 'Seven']);
    }

    public function testDropRemovesEveryListedTableAndTheMetadataLast(): void
    {
        $tables = $this->tables($this->source);
        $this->assertContains(self::COLLECTION, $tables);
        $this->assertContains('users', $tables);

        $this->assertSame(\count($tables) + 1, (new Drop())->run($this->source));

        foreach ($tables as $table) {
            $this->assertFalse($this->source->collectionExists($table), "{$table} must be dropped");
        }
        $this->assertFalse($this->source->collectionExists(Database::METADATA), '_metadata must be dropped');
        $this->assertNeighbourIsIntact();
    }

    public function testDropResumesAfterAnInterruption(): void
    {
        $tables = $this->tables($this->source);
        $interrupted = [self::COLLECTION, 'users'];
        foreach ($interrupted as $table) {
            Drop::table($this->source, $table);
        }

        $this->assertSame($tables, $this->tables($this->source), 'An interrupted drop leaves every _metadata row, the dropped tables included');

        $this->assertSame(\count($tables) + 1 - \count($interrupted), (new Drop())->run($this->source));

        foreach ($tables as $table) {
            $this->assertFalse($this->source->collectionExists($table), "{$table} must be dropped");
        }
        $this->assertFalse($this->source->collectionExists(Database::METADATA));
        $this->assertSame(0, (new Drop())->run($this->source), 'A drop that already finished has nothing left to drop');
        $this->assertNeighbourIsIntact();
    }

    public function testDropRefusesASharedTablesHandle(): void
    {
        $shared = $this->fixture->shared();
        $destination = $this->fixture->destination($this->seven);

        $this->assertTrue($this->refused($shared), 'Dropping the tenantless shared namespace must be refused');
        $this->assertTrue($this->refused($destination), 'Dropping through a tenant of the shared namespace must be refused');

        $this->assertTrue($shared->collectionExists(Database::METADATA));
        $this->assertTrue($shared->collectionExists('users'));
    }

    private function refused(Database $handle): bool
    {
        try {
            (new Drop())->run($handle);
        } catch (\InvalidArgumentException) {
            return true;
        }

        return false;
    }

    /**
     * @return list<string>
     */
    private function tables(Database $database): array
    {
        return $database->getAuthorization()->skip(static function () use ($database): array {
            $tables = [];
            foreach ($database->cursor(Database::METADATA) as $metadata) {
                $tables[] = $metadata->getId();
            }
            \sort($tables);

            return $tables;
        });
    }

    private function assertNeighbourIsIntact(): void
    {
        $this->assertTrue($this->neighbour->collectionExists(Database::METADATA), "Project 8's _metadata must survive");

        foreach ($this->tables($this->neighbour) as $table) {
            $this->assertTrue($this->neighbour->collectionExists($table), "Project 8's {$table} must survive");
        }
    }
}
