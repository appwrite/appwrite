<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\ProjectScope;
use PDO;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Capability;
use Utopia\Database\Collection;
use Utopia\Database\Document;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Pool;

/**
 * A documentsdb database keeps attributes its tables never declared. Its rows have to
 * reach the shared tables with every one of them, or the legacy source is dropped with
 * the only copy.
 */
#[Group('relocation')]
final class SchemalessTest extends TestCase
{
    private const string DOCUMENTS = 'documentsdb_db_main';

    private Fixture $fixture;

    private Document $project;

    private string $table;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();

        $adapter = new SchemalessSQLite(new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]));
        $this->fixture->pools->add(new Pool(new Stack(), self::DOCUMENTS, 1, static fn (): SchemalessSQLite => $adapter, 1.0));

        $this->fixture->shared();
        $this->fixture->shared(self::DOCUMENTS, system: false);

        $this->project = $this->fixture->project('7');
        $this->fixture->legacy($this->project);
        $product = $this->fixture->legacy($this->project, self::DOCUMENTS, system: false);

        $database = $this->fixture->create($this->fixture->source($this->project), 'databases', [
            '$id' => 'documents',
            'name' => 'Documents',
            'type' => DATABASE_TYPE_DOCUMENTSDB,
            'database' => self::DOCUMENTS,
        ]);

        $this->table = 'database_' . $database->getSequence() . '_collection_1';
        $product->createCollection(Collection::create(id: $this->table, attributes: [Attribute::string('title', 128)]));
    }

    public function testTheHandlesOfASchemalessDatabaseKeepEveryAttribute(): void
    {
        $handles = $this->fixture->handles;

        foreach ([
            $handles->source($this->project, self::DOCUMENTS, schemaless: true),
            $handles->destination($this->project, self::DOCUMENTS, Fixture::NAMESPACE, schemaless: true),
        ] as $database) {
            $this->assertFalse($database->getAdapter()->supports(Capability::DefinedAttributes), 'A documentsdb handle is schemaless, as the tenant factory makes it');
            $this->assertFalse($database->isDroppingUnknownAttributes(), 'A documentsdb handle must not strip attributes its table never declared');
        }

        foreach ([
            $handles->source($this->project, self::DOCUMENTS),
            $handles->destination($this->project, self::DOCUMENTS, Fixture::NAMESPACE),
        ] as $database) {
            $this->assertTrue($database->getAdapter()->supports(Capability::DefinedAttributes));
            $this->assertTrue($database->isDroppingUnknownAttributes());
        }
    }

    public function testASchemalessRequestOnAnAdapterWithoutTheModeKeepsItsSchema(): void
    {
        $destination = $this->fixture->handles->destination($this->project, Fixture::MAIN, Fixture::NAMESPACE, schemaless: true);

        $this->assertTrue($destination->getAdapter()->supports(Capability::DefinedAttributes));
    }

    public function testAScopeOverASchemalessDestinationKeepsAttributesTheTableNeverDeclared(): void
    {
        $scope = $this->scope(schemaless: true);
        $row = $this->row();

        $translated = $scope->translateDocument($this->table, $row);

        $this->assertSame($row->getArrayCopy(), $translated->getArrayCopy());
        $this->assertSame([], $scope->discrepancies());
    }

    public function testAScopeOverASchemaDestinationDropsAndRecordsAttributesTheTableNeverDeclared(): void
    {
        $scope = $this->scope(schemaless: false);

        $translated = $scope->translateDocument($this->table, $this->row());

        $this->assertSame(['$id' => 'note', 'title' => 'Kept'], $translated->getArrayCopy());
        $this->assertSame([
            $this->table . '.body: a value was dropped from 1 translated row(s), e.g. note, because the destination schema has no such attribute',
            $this->table . '.tags: a value was dropped from 1 translated row(s), e.g. note, because the destination schema has no such attribute',
        ], $scope->discrepancies());
    }

    private function scope(bool $schemaless): ProjectScope
    {
        $handles = $this->fixture->handles;
        $main = new ProjectScope($this->fixture->source($this->project), $this->fixture->destination($this->project), Fixture::system());
        $destination = $handles->destination($this->project, self::DOCUMENTS, Fixture::NAMESPACE, $schemaless);

        $scope = new ProjectScope(
            $handles->source($this->project, self::DOCUMENTS, $schemaless),
            $destination,
            Fixture::system(),
            $main->resolver(),
        );

        $destination->createCollection(Collection::create(id: $scope->translate($this->table), attributes: [Attribute::string('title', 128)]));

        return $scope;
    }

    private function row(): Document
    {
        return new Document([
            '$id' => 'note',
            'title' => 'Kept',
            'body' => ['heading' => 'Undeclared', 'pages' => 3],
            'tags' => ['draft', 'shared'],
        ]);
    }
}
