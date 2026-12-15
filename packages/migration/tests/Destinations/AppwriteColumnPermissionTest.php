<?php

declare(strict_types=1);

namespace Utopia\Migration\Tests\Destinations;

use PHPUnit\Framework\TestCase;
use Utopia\Database\Collection;
use Utopia\Database\Database as UtopiaDatabase;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Database\Column;
use Utopia\Migration\Resources\Database\Columns\Text;
use Utopia\Migration\Resources\Database\Table;

/**
 * A grant may name one of the table's columns, and the destination creates the table before
 * any of them: the columns arrive one at a time, each through its own createField(). The
 * library judges a column-scoped grant against the columns the collection has, so passing one
 * to createCollection() names a column that does not exist yet and the whole set is refused --
 * taking every table with the feature down with it, after its metadata row has been written.
 *
 * So the scoped grants are held back and replayed as their columns appear.
 */
final class AppwriteColumnPermissionTest extends TestCase
{
    use TransfersColumns;

    #[\Override]
    protected function setUp(): void
    {
        parent::setUp();
        self::registerSubqueryFilters();
    }

    public function testATableWithAColumnScopedGrantIsCreated(): void
    {
        [$database, $destination, $column] = $this->transferColumn(
            static fn (Table $table): Column => new Text('name', $table, size: 128),
            permissions: [Permission::read(Role::any(), 'name')],
        );

        $this->assertSame([], $this->errorMessages($destination), 'The transfer must not report an error');
        $this->assertSame(Resource::STATUS_SUCCESS, $column->getStatus());
        $this->assertNotEmpty($this->document($database, 'databases', 'shop')->getId(), 'The database must exist');
    }

    public function testTheGrantLandsOnTheCollectionWithItsColumn(): void
    {
        [$database] = $this->transferColumn(
            static fn (Table $table): Column => new Text('name', $table, size: 128),
            permissions: [Permission::read(Role::any(), 'name')],
        );

        $this->assertSame(
            [Permission::read(Role::any(), 'name')],
            $this->tableCollection($database)->declaredPermissions(),
            'The grant must reach the collection once the column it names exists',
        );
    }

    /**
     * The grant must not be widened on its way through. Permission::withoutColumns() strips the
     * column and keeps the grant, which is what the metadata row wants -- it answers who may see
     * the table in a listing -- and is exactly wrong for the collection: read("any", "name")
     * would become read("any") and open every column, for the length of the migration and for
     * good if it stopped partway.
     */
    public function testTheGrantIsNotWidenedWhileItsColumnIsMissing(): void
    {
        $database = $this->projectDatabase();

        [, $destination] = $this->transferColumn(
            // A column the grant does not name, so the grant is still pending when it is created.
            static fn (Table $table): Column => new Text('description', $table, size: 128),
            $database,
            permissions: [Permission::read(Role::any(), 'salary')],
        );

        $this->assertSame([], $this->errorMessages($destination));

        $permissions = $this->tableCollection($database)->declaredPermissions();
        $this->assertNotContains(Permission::read(Role::any()), $permissions ?? [], 'A pending grant must not be widened to the whole row');
        $this->assertNotContains(Permission::read(Role::any(), 'salary'), $permissions ?? [], 'A grant must not be set before its column exists');
    }

    public function testOnlyTheGrantsWhoseColumnsExistAreApplied(): void
    {
        $database = $this->projectDatabase();

        $this->transferColumn(
            static fn (Table $table): Column => new Text('name', $table, size: 128),
            $database,
            permissions: [
                Permission::read(Role::any(), 'name'),
                Permission::read(Role::users(), 'salary'),
                Permission::update(Role::any()),
            ],
        );

        $this->assertEqualsCanonicalizing(
            [Permission::read(Role::any(), 'name'), Permission::update(Role::any())],
            $this->tableCollection($database)->declaredPermissions(),
            'A grant naming a column the transfer never created must stay off the collection',
        );
    }

    /**
     * The row's own permissions answer a different question -- who may see the table in a
     * listing -- and the library refuses a row permission that names a column, so the column is
     * dropped there rather than the grant.
     */
    public function testTheMetadataRowKeepsTheVerbatimListBesideTheWidenedOne(): void
    {
        $database = $this->projectDatabase();

        $this->transferColumn(
            static fn (Table $table): Column => new Text('name', $table, size: 128),
            $database,
            permissions: [Permission::read(Role::any(), 'name')],
        );

        $shop = $this->document($database, 'databases', 'shop');
        $row = $this->document($database, 'database_'.$shop->getSequence(), 'products');

        $this->assertSame([Permission::read(Role::any())], $row->getPermissions());
        $this->assertSame([Permission::read(Role::any(), 'name')], $row->getAttribute('columnPermissions'));
    }

    private function tableCollection(UtopiaDatabase $database): Collection
    {
        $shop = $this->document($database, 'databases', 'shop');
        $table = $this->document($database, 'database_'.$shop->getSequence(), 'products');
        $collectionId = 'database_'.$shop->getSequence().'_collection_'.$table->getSequence();

        return $database->getAuthorization()->skip(
            static fn (): Collection => $database->getCollection($collectionId),
        );
    }
}
