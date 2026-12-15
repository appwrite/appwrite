<?php

namespace Utopia\Migration\Tests\Destinations;

use Override;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory as MemoryAdapter;
use Utopia\Database\Attribute as UtopiaAttribute;
use Utopia\Database\Collection;
use Utopia\Database\Database as UtopiaDatabase;
use Utopia\Database\Document as UtopiaDocument;
use Utopia\Database\Query;
use Utopia\Migration\Destinations\Appwrite as AppwriteDestination;
use Utopia\Migration\Destinations\OnDuplicate;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Database\Columns\Text;
use Utopia\Migration\Resources\Database\Database as DatabaseResource;
use Utopia\Migration\Resources\Database\Index;
use Utopia\Migration\Resources\Database\Row;
use Utopia\Migration\Resources\Database\Table;
use Utopia\Migration\Tests\Adapters\MockSource;
use Utopia\Migration\Transfer;
use Utopia\Migration\Warning;
use Utopia\Query\Schema\ColumnType;

final class AppwriteRowImportTest extends TestCase
{
    private const string DATABASE_ID = 'shop';

    private const string TABLE_ID = 'items';

    private UtopiaDatabase $database;

    private AppwriteDestination $destination;

    #[Override]
    protected function setUp(): void
    {
        parent::setUp();
        self::registerSubqueryFilters();
        $this->database = $this->projectDatabase();
        $this->destination = $this->destination();
    }

    public function testRowImportDropsConsecutiveUndeclaredFields(): void
    {
        $this->import(['name'], [
            'row' => [
                'name' => 'kept',
                'orphanFirst' => 'dropped',
                'orphanSecond' => 'dropped',
                'orphanThird' => 'dropped',
            ],
        ]);

        $this->assertSame([], $this->destination->getErrors());
        $this->assertSame(['name' => 'kept'], $this->storedFields('row'));
    }

    public function testRowImportKeepsDeclaredFieldsBetweenUndeclaredOnes(): void
    {
        $this->import(['name', 'title'], [
            'row' => [
                'orphanFirst' => 'dropped',
                'name' => 'kept',
                'orphanSecond' => 'dropped',
                'orphanThird' => 'dropped',
                'title' => 'also kept',
            ],
        ]);

        $this->assertSame([], $this->destination->getErrors());
        $this->assertSame(['name' => 'kept', 'title' => 'also kept'], $this->storedFields('row'));
    }

    public function testRowImportStoresFullyDeclaredRowsUnchanged(): void
    {
        $this->import(['name', 'title'], [
            'first' => ['name' => 'one', 'title' => 'first title'],
            'second' => ['name' => 'two', 'title' => 'second title'],
        ]);

        $this->assertSame([], $this->destination->getErrors());
        $this->assertSame(['name' => 'one', 'title' => 'first title'], $this->storedFields('first'));
        $this->assertSame(['name' => 'two', 'title' => 'second title'], $this->storedFields('second'));
    }

    /**
     * One bulk write carries a whole batch, so a unique violation stores none of its rows. All of
     * them are errors: counted as imported, a restore that lost a table's rows reads as a success.
     */
    public function testEveryRowOfAFailedBatchIsAnError(): void
    {
        $transfer = $this->importOverUniqueIndex();

        $this->assertSame(
            ["Unique index violation on 'unique_code': none of the 3 rows in this batch were imported"],
            $this->errorMessages(),
            'A failed batch is reported once, not once per row',
        );

        $rows = $transfer->getStatusCounters()[Resource::TYPE_ROW];
        $this->assertSame(3, $rows[Resource::STATUS_ERROR], 'Every row of the failed batch must be counted as an error');
        $this->assertSame(0, $rows[Resource::STATUS_SUCCESS], 'No row of the failed batch was stored');

        foreach (['first', 'second', 'third'] as $rowId) {
            $this->assertTrue($this->stored($rowId)->isEmpty(), "Row '{$rowId}' must not be stored");
        }
    }

    /**
     * A bulk write outside a transaction keeps the rows written before the one that failed: a
     * stored row is not an error, or a retry is told to import rows the destination already has.
     */
    public function testARowStoredByAFailedBatchIsNotAnError(): void
    {
        $this->database = $this->projectDatabase(new UtopiaDatabase(
            new class () extends MemoryAdapter {
                #[Override]
                public function withTransaction(callable $callback): mixed
                {
                    return $callback();
                }
            },
            new Cache(new MemoryCache()),
        ));
        $this->destination = $this->destination();

        $transfer = $this->importOverUniqueIndex();

        $this->assertSame(
            ["Unique index violation on 'unique_code': 2 of the 3 rows in this batch were not imported"],
            $this->errorMessages(),
        );

        $rows = $transfer->getStatusCounters()[Resource::TYPE_ROW];
        $this->assertSame(2, $rows[Resource::STATUS_ERROR], 'Only the rows the write left out are errors');
        $this->assertSame(1, $rows[Resource::STATUS_SUCCESS], 'The row written before the violation is stored');

        $this->assertSame(['code' => 'shared'], $this->storedFields('first'));
        foreach (['second', 'third'] as $rowId) {
            $this->assertTrue($this->stored($rowId)->isEmpty(), "Row '{$rowId}' must not be stored");
        }
    }

    /**
     * A row the destination already held is not one a failed batch stored: read as imported, the
     * rejected row would hide behind whatever was there before it.
     */
    public function testARowAlreadyInTheDestinationIsAnErrorOfAFailedBatch(): void
    {
        $transfer = $this->importCodes(
            ['first' => 'incoming', 'second' => 'new'],
            beforeRows: fn () => $this->database->createDocument($this->rowCollection(), new UtopiaDocument([
                '$id' => 'first',
                'code' => 'kept',
            ])),
        );

        $this->assertSame(
            ['Document already exists: none of the 2 rows in this batch were imported'],
            $this->errorMessages(),
        );

        $rows = $transfer->getStatusCounters()[Resource::TYPE_ROW];
        $this->assertSame(2, $rows[Resource::STATUS_ERROR], 'The row that was already there was not imported either');
        $this->assertSame(0, $rows[Resource::STATUS_SUCCESS]);

        $this->assertSame(['code' => 'kept'], $this->storedFields('first'));
        $this->assertTrue($this->stored('second')->isEmpty(), "Row 'second' must not be stored");
    }

    /**
     * An overwrite outside a transaction updates the rows before the one that fails. Written again
     * row by row, each row's outcome is known: one that was there before and took the update is
     * imported, not an error for having existed.
     */
    public function testARowAnOverwriteUpdatedBeforeFailingIsNotAnError(): void
    {
        $this->database = $this->projectDatabase(new class (new MemoryAdapter(), new Cache(new MemoryCache())) extends UtopiaDatabase {
            /**
             * The Memory adapter has no upsert. Each row is written on its own here, which is how
             * an adapter without a transaction leaves a batch that fails partway.
             *
             * @param array<UtopiaDocument> $documents
             */
            #[Override]
            public function upsertDocuments(
                string $collection,
                array $documents,
                int $batchSize = self::BATCH_SIZE,
                ?callable $onNext = null,
                ?string $increase = null,
            ): int {
                foreach ($documents as $document) {
                    if ($this->getDocument($collection, $document->getId())->isEmpty()) {
                        $this->createDocument($collection, $document);
                    } else {
                        $this->updateDocument($collection, $document->getId(), $document);
                    }
                }

                return \count($documents);
            }
        });
        $this->destination = $this->destination(OnDuplicate::Overwrite);

        $transfer = $this->importCodes(
            ['first' => 'updated', 'second' => 'new', 'third' => \str_repeat('x', 65)],
            beforeRows: fn () => $this->database->createDocument($this->rowCollection(), new UtopiaDocument([
                '$id' => 'first',
                'code' => 'old',
            ])),
        );

        $errors = $this->errorMessages();
        $this->assertCount(1, $errors);
        $this->assertStringEndsWith(': 1 of the 3 rows in this batch were not imported', $errors[0]);

        $rows = $transfer->getStatusCounters()[Resource::TYPE_ROW];
        $this->assertSame(1, $rows[Resource::STATUS_ERROR], 'Only the row whose code is too long is an error');
        $this->assertSame(2, $rows[Resource::STATUS_SUCCESS], 'The updated row and the new one before the failure are imported');

        $this->assertSame(['code' => 'updated'], $this->storedFields('first'));
        $this->assertSame(['code' => 'new'], $this->storedFields('second'));
        $this->assertTrue($this->stored('third')->isEmpty(), "Row 'third' must not be stored");
    }

    /**
     * A source can list a unique index it never built, over rows that violate it. Built after the
     * rows land, it cannot exist: the rows stay, and the index is a warning, not a failed migration.
     */
    public function testAUniqueIndexItsRowsViolateIsAWarning(): void
    {
        $database = new DatabaseResource(
            id: self::DATABASE_ID,
            name: 'Shop',
            type: 'tablesdb',
            database: 'source-dsn',
            databaseStatus: 'ready',
        );
        $table = new Table($database, 'Items', self::TABLE_ID);

        $source = new class () extends MockSource {
            #[Override]
            public function supportsDatabaseStatus(): bool
            {
                return true;
            }
        };
        $source->pushMockResource($database);
        $source->pushMockResource($table);
        $source->pushMockResource((new Text('code', $table, size: 64))->setId('code'));
        $source->pushMockResource(new Row('first', $table, ['code' => 'shared']));
        $source->pushMockResource(new Row('second', $table, ['code' => 'shared']));
        $source->pushMockResource(new Index(
            id: 'unique_code',
            key: 'unique_code',
            table: $table,
            type: 'unique',
            columns: ['code'],
        ));

        $transfer = new Transfer($source, $this->destination);
        $this->database->getAuthorization()->skip(static function () use ($transfer): void {
            $noop = static function (): void {
            };
            $transfer->run([Resource::TYPE_DATABASE, Resource::TYPE_TABLE, Resource::TYPE_COLUMN], $noop);
            $transfer->run([Resource::TYPE_ROW], $noop);
            $transfer->run([Resource::TYPE_INDEX], $noop);
        });

        $this->assertSame([], $this->destination->getErrors());
        $this->assertSame(['code' => 'shared'], $this->storedFields('first'));
        $this->assertSame(['code' => 'shared'], $this->storedFields('second'));

        $warnings = $this->destination->getWarnings();
        $this->assertCount(1, $warnings);
        $warning = $warnings[0];
        $this->assertInstanceOf(Warning::class, $warning);
        $this->assertSame(
            "Unique index 'unique_code' was not created: rows already in the table violate it",
            $warning->getMessage(),
        );

        $indexes = $transfer->getStatusCounters()[Resource::TYPE_INDEX];
        $this->assertSame(1, $indexes[Resource::STATUS_WARNING]);
        $this->assertSame(0, $indexes[Resource::STATUS_ERROR]);

        $stored = $this->database->getAuthorization()->skip(
            fn (): array => $this->database->find('indexes', [Query::equal('key', ['unique_code'])]),
        );
        $this->assertCount(1, $stored);
        $this->assertSame('failed', $stored[0]->getAttribute('status'));
    }

    /**
     * Three rows in one batch, two of them sharing the value of a unique index built before them.
     */
    private function importOverUniqueIndex(): Transfer
    {
        return $this->importCodes(['first' => 'shared', 'second' => 'shared', 'third' => 'distinct'], unique: true);
    }

    /**
     * @param array<string, string> $codes each row's code, by row ID, imported as one batch
     * @param (\Closure(): mixed)|null $beforeRows run once the table exists and before its rows are imported
     */
    private function importCodes(array $codes, bool $unique = false, ?\Closure $beforeRows = null): Transfer
    {
        $database = new DatabaseResource(
            id: self::DATABASE_ID,
            name: 'Shop',
            type: 'tablesdb',
            database: 'source-dsn',
            databaseStatus: 'ready',
        );
        $table = new Table($database, 'Items', self::TABLE_ID);

        $source = new class () extends MockSource {
            #[Override]
            public function supportsDatabaseStatus(): bool
            {
                return true;
            }
        };
        $source->pushMockResource($database);
        $source->pushMockResource($table);
        $source->pushMockResource((new Text('code', $table, size: 64))->setId('code'));
        if ($unique) {
            $source->pushMockResource(new Index(
                id: 'unique_code',
                key: 'unique_code',
                table: $table,
                type: 'unique',
                columns: ['code'],
            ));
        }
        foreach ($codes as $rowId => $code) {
            $source->pushMockResource(new Row($rowId, $table, ['code' => $code]));
        }

        $transfer = new Transfer($source, $this->destination);
        $this->database->getAuthorization()->skip(static function () use ($transfer, $unique, $beforeRows): void {
            $noop = static function (): void {
            };
            $transfer->run([Resource::TYPE_DATABASE, Resource::TYPE_TABLE, Resource::TYPE_COLUMN], $noop);
            if ($unique) {
                $transfer->run([Resource::TYPE_INDEX], $noop);
            }
            if ($beforeRows !== null) {
                $beforeRows();
            }
            $transfer->run([Resource::TYPE_ROW], $noop);
        });

        return $transfer;
    }

    /**
     * @return list<string>
     */
    private function errorMessages(): array
    {
        $messages = [];
        foreach ($this->destination->getErrors() as $error) {
            $this->assertInstanceOf(\Throwable::class, $error);
            $messages[] = $error->getMessage();
        }

        return $messages;
    }

    /**
     * @param list<string> $columnKeys
     * @param array<string, array<string, mixed>> $rows
     */
    private function import(array $columnKeys, array $rows): void
    {
        $database = new DatabaseResource(
            id: self::DATABASE_ID,
            name: 'Shop',
            type: 'tablesdb',
            database: 'source-dsn',
            databaseStatus: 'ready',
        );
        $table = new Table($database, 'Items', self::TABLE_ID);

        $source = new class () extends MockSource {
            #[Override]
            public function supportsDatabaseStatus(): bool
            {
                return true;
            }
        };
        $source->pushMockResource($database);
        $source->pushMockResource($table);
        foreach ($columnKeys as $columnKey) {
            $source->pushMockResource((new Text($columnKey, $table, size: 64))->setId($columnKey));
        }
        foreach ($rows as $rowId => $data) {
            $source->pushMockResource(new Row($rowId, $table, $data));
        }

        $transfer = new Transfer($source, $this->destination);
        $this->database->getAuthorization()->skip(
            static fn () => $transfer->run(
                [Resource::TYPE_DATABASE, Resource::TYPE_TABLE, Resource::TYPE_COLUMN, Resource::TYPE_ROW],
                static function (): void {
                },
            ),
        );
    }

    /**
     * @return array<string, mixed>
     */
    private function storedFields(string $rowId): array
    {
        $row = $this->stored($rowId);

        $this->assertFalse($row->isEmpty(), "Row '{$rowId}' must be stored");

        return \array_filter(
            $row->getArrayCopy(),
            static fn (string $key): bool => !\str_starts_with($key, '$'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    private function stored(string $rowId): UtopiaDocument
    {
        return $this->database->getAuthorization()->skip(
            fn (): UtopiaDocument => $this->database->getDocument($this->rowCollection(), $rowId),
        );
    }

    private function rowCollection(): string
    {
        $database = $this->database;

        return $database->getAuthorization()->skip(static function () use ($database): string {
            $metadata = $database->getDocument('databases', self::DATABASE_ID);
            $table = $database->getDocument('database_'.$metadata->getSequence(), self::TABLE_ID);

            return 'database_'.$metadata->getSequence().'_collection_'.$table->getSequence();
        });
    }

    private static function registerSubqueryFilters(): void
    {
        static $registered = false;
        if ($registered) {
            return;
        }
        $registered = true;

        UtopiaDatabase::addFilter(
            'subQueryAttributes',
            static fn (mixed $value) => null,
            static fn (mixed $value, UtopiaDocument $document, UtopiaDatabase $database): array => $database->getAuthorization()->skip(
                static fn (): array => $database->find('attributes', [
                    Query::equal('collectionInternalId', [$document->getSequence()]),
                    Query::equal('databaseInternalId', [$document->getAttribute('databaseInternalId')]),
                ]),
            ),
        );
        UtopiaDatabase::addFilter(
            'subQueryIndexes',
            static fn (mixed $value) => null,
            static fn (mixed $value, UtopiaDocument $document, UtopiaDatabase $database): array => $database->getAuthorization()->skip(
                static fn (): array => $database->find('indexes', [
                    Query::equal('collectionInternalId', [$document->getSequence()]),
                    Query::equal('databaseInternalId', [$document->getAttribute('databaseInternalId')]),
                ]),
            ),
        );
    }

    private function destination(OnDuplicate $onDuplicate = OnDuplicate::Fail): AppwriteDestination
    {
        $database = $this->database;

        return new AppwriteDestination(
            project: 'destination-project',
            endpoint: 'http://example.test/v1',
            key: 'test-key',
            dbForProject: $database,
            getDatabasesDB: static fn (UtopiaDocument $document): UtopiaDatabase => $database,
            collectionStructure: [
                'attributes' => [
                    $this->attributeArray('databaseInternalId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                    $this->attributeArray('databaseId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                    $this->attributeArray('name', ColumnType::String, size: 256),
                    $this->attributeArray('description', ColumnType::String, size: 1024),
                    $this->attributeArray('enabled', ColumnType::Boolean, default: true),
                    $this->attributeArray('documentSecurity', ColumnType::Boolean, default: false),
                    $this->attributeArray('columnPermissions', ColumnType::String, default: [], size: 1000000, filters: ['json']),
                    $this->attributeArray('search', ColumnType::String, size: 16384),
                    $this->attributeArray('attributes', ColumnType::String, size: 16384, filters: ['subQueryAttributes']),
                    $this->attributeArray('indexes', ColumnType::String, size: 16384, filters: ['subQueryIndexes']),
                ],
                'indexes' => [],
            ],
            dbForPlatform: $database,
            projectInternalId: '1',
            onDuplicate: $onDuplicate,
        );
    }

    private function projectDatabase(
        UtopiaDatabase $database = new UtopiaDatabase(new MemoryAdapter(), new Cache(new MemoryCache())),
    ): UtopiaDatabase {
        $database
            ->setDatabase('appwrite')
            ->setNamespace('_project');
        $database->create();

        $database->createCollection(Collection::create(
            id: 'databases',
            attributes: [
                $this->attribute('name', ColumnType::String, required: true, size: 256),
                $this->attribute('description', ColumnType::String, size: 1024),
                $this->attribute('enabled', ColumnType::Boolean, default: true),
                $this->attribute('search', ColumnType::String, size: 16384),
                $this->attribute('originalId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('type', ColumnType::String, default: 'tablesdb', size: 128),
                $this->attribute('database', ColumnType::String, size: 2000),
                $this->attribute('status', ColumnType::String, size: 16),
            ],
        ));

        $database->createCollection(Collection::create(
            id: 'attributes',
            attributes: [
                $this->attribute('key', ColumnType::String, size: 256),
                $this->attribute('description', ColumnType::String, size: 1024),
                $this->attribute('databaseInternalId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('databaseId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('collectionInternalId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('collectionId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('type', ColumnType::String, size: 256),
                $this->attribute('status', ColumnType::String, size: 64),
                $this->attribute('size', ColumnType::Integer),
                $this->attribute('required', ColumnType::Boolean, default: false),
                $this->attribute('signed', ColumnType::Boolean, default: true),
                $this->attribute('default', ColumnType::String, size: 16384),
                $this->attribute('array', ColumnType::Boolean, default: false),
                $this->attribute('format', ColumnType::String, size: 64),
                $this->attribute('formatOptions', ColumnType::String, size: 16384, filters: ['json']),
                $this->attribute('filters', ColumnType::String, size: 64, array: true),
                $this->attribute('options', ColumnType::String, size: 16384, filters: ['json']),
            ],
        ));

        $database->createCollection(Collection::create(
            id: 'indexes',
            attributes: [
                $this->attribute('key', ColumnType::String, size: 256),
                $this->attribute('description', ColumnType::String, size: 1024),
                $this->attribute('status', ColumnType::String, size: 64),
                $this->attribute('databaseInternalId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('databaseId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('collectionInternalId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('collectionId', ColumnType::String, size: UtopiaDatabase::LENGTH_KEY),
                $this->attribute('type', ColumnType::String, size: 16),
                $this->attribute('attributes', ColumnType::String, size: 256, array: true),
                $this->attribute('lengths', ColumnType::Integer, array: true),
                $this->attribute('orders', ColumnType::String, size: 4, array: true),
                $this->attribute('error', ColumnType::String, size: 2048),
            ],
        ));

        return $database;
    }

    /**
     * @param array<string> $filters
     * @return array<string, mixed>
     */
    private function attributeArray(
        string $id,
        ColumnType $type,
        mixed $default = null,
        int $size = 0,
        array $filters = [],
    ): array {
        return [
            '$id' => $id,
            'type' => $type->value,
            'size' => $size,
            'required' => false,
            'default' => $default,
            'array' => false,
            'signed' => true,
            'filters' => $filters,
        ];
    }

    /**
     * @param array<string> $filters
     */
    private function attribute(
        string $id,
        ColumnType $type,
        bool $required = false,
        mixed $default = null,
        int $size = 0,
        bool $array = false,
        array $filters = [],
    ): UtopiaAttribute {
        return UtopiaAttribute::fromArray([
            'key' => $id,
            'type' => $type,
            'size' => $size,
            'required' => $required,
            'default' => $default,
            'array' => $array,
            'filters' => $filters,
        ]);
    }
}
