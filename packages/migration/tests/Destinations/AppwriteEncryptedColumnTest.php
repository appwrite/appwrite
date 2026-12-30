<?php

declare(strict_types=1);

namespace Utopia\Migration\Tests\Destinations;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute\Update as AttributeUpdate;
use Utopia\Database\Database as UtopiaDatabase;
use Utopia\Database\Document as UtopiaDocument;
use Utopia\Database\Filter\Registry;
use Utopia\Migration\Destinations\Appwrite as AppwriteDestination;
use Utopia\Migration\Destinations\OnDuplicate;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Database\Column;
use Utopia\Migration\Resources\Database\Columns\LongText;
use Utopia\Migration\Resources\Database\Columns\MediumText;
use Utopia\Migration\Resources\Database\Columns\RegularText;
use Utopia\Migration\Resources\Database\Columns\Text;
use Utopia\Migration\Resources\Database\Columns\Varchar;
use Utopia\Migration\Resources\Database\Table;
use Utopia\Migration\Sources\Appwrite as AppwriteSource;
use Utopia\Migration\Transfer;

final class AppwriteEncryptedColumnTest extends TestCase
{
    use TransfersColumns;

    private const string OLDER_UPDATED_AT = '2020-01-01T00:00:00.000+00:00';

    private const string NEWER_UPDATED_AT = '2030-01-01T00:00:00.000+00:00';

    private const string VALUE = 'the original value';

    #[\Override]
    protected function setUp(): void
    {
        parent::setUp();
        self::registerSubqueryFilters();
    }

    /**
     * @return iterable<string, array{class-string<Column>, string, int}>
     */
    public static function textColumns(): iterable
    {
        yield 'string' => [Text::class, Column::TYPE_STRING, 2048];
        yield 'varchar' => [Varchar::class, Column::TYPE_VARCHAR, 2048];
        yield 'text' => [RegularText::class, Column::TYPE_TEXT, 65535];
        yield 'mediumtext' => [MediumText::class, Column::TYPE_MEDIUMTEXT, 16777215];
        yield 'longtext' => [LongText::class, Column::TYPE_LONGTEXT, 2147483647];
    }

    /**
     * @param class-string<Column> $class
     */
    #[DataProvider('textColumns')]
    public function testAMigratedColumnKeepsItsEncryption(string $class, string $type, int $size): void
    {
        $source = $this->sourceDatabase($class, $size);
        $destination = $this->encryptingDatabase();
        $target = $this->migrate($source, $destination);

        $this->assertSame([], $this->errorMessages($target));
        $this->assertSame($type, $this->attributeDocument($destination)->getAttribute('type'));
        $this->assertEncrypted($destination);
    }

    /**
     * A backup archive holds each column as JSON, and a restore builds it back with `fromArray()`.
     *
     * @param class-string<Text|Varchar|RegularText|MediumText|LongText> $class
     */
    #[DataProvider('textColumns')]
    public function testAnArchivedColumnKeepsItsEncryption(string $class, string $type, int $size): void
    {
        [$destination, $target] = $this->transferColumn(
            static function (Table $table) use ($class, $type, $size): Column {
                $column = AppwriteSource::getColumn($table, self::columnPayload($type, $size, ['encrypt' => true]));

                return self::restore($class, $column);
            },
            $this->encryptingDatabase(),
        );

        $this->assertSame([], $this->errorMessages($target));
        $this->addRow($destination);
        $this->assertEncrypted($destination);
    }

    public function testEveryFilterOfAStoredColumnReachesTheTable(): void
    {
        [$destination, $target] = $this->transferColumn(
            static fn (Table $table): Column => AppwriteSource::getColumn(
                $table,
                new UtopiaDocument(self::columnPayload(Column::TYPE_STRING, 2048, ['filters' => ['json', 'encrypt']])),
            ),
            $this->encryptingDatabase(),
        );

        $this->assertSame([], $this->errorMessages($target));
        $this->assertSame(['json', 'encrypt'], $this->attributeDocument($destination)->getAttribute('filters'));
        $this->assertSame(['json', 'encrypt'], $this->physicalColumn($destination, 'secret')->filters);
    }

    public function testAnArchivedColumnWithoutFiltersIsStillRestored(): void
    {
        [$destination, $target] = $this->transferColumn(
            static fn (Table $table): Column => self::restore(Text::class, new Text('secret', $table, size: 2048), hasFilters: false),
        );

        $this->assertSame([], $this->errorMessages($target));
        $this->assertSame([], $this->physicalColumn($destination, 'secret')->filters);
    }

    public function testAnOverwriteEncryptsAColumnThatWasCopiedWithoutEncryption(): void
    {
        $database = $this->encryptingDatabase();
        $this->transferColumn(
            static fn (Table $table): Column => new Text('secret', $table, size: 2048),
            $database,
            OnDuplicate::Fail,
            self::OLDER_UPDATED_AT,
        );

        [, $target] = $this->transferColumn(
            static fn (Table $table): Column => AppwriteSource::getColumn($table, self::columnPayload(Column::TYPE_STRING, 2048, ['encrypt' => true])),
            $database,
            OnDuplicate::Overwrite,
            self::NEWER_UPDATED_AT,
        );

        $this->assertSame([], $this->errorMessages($target));
        $this->addRow($database);
        $this->assertEncrypted($database);
    }

    public function testAnOverwriteUpdatesAnEncryptedColumnInPlace(): void
    {
        $database = $this->encryptingDatabase();
        $encrypted = static fn (int $size): callable => static fn (Table $table): Column => AppwriteSource::getColumn(
            $table,
            self::columnPayload(Column::TYPE_STRING, $size, ['encrypt' => true]),
        );
        $this->transferColumn($encrypted(1024), $database, OnDuplicate::Fail, self::OLDER_UPDATED_AT);
        $this->addRow($database);

        [, $target] = $this->transferColumn($encrypted(2048), $database, OnDuplicate::Overwrite, self::NEWER_UPDATED_AT);

        $this->assertSame([], $this->errorMessages($target));
        $this->assertSame(2048, $this->physicalColumn($database, 'secret')->size);
        // The row was written before the overwrite: a dropped and recreated column would have lost its value.
        $this->assertEncrypted($database);
    }

    /**
     * @return iterable<string, array{string, array<string>, array<string>}>
     */
    public static function typeFilters(): iterable
    {
        yield 'datetime, not stored' => [Column::TYPE_DATETIME, [], ['datetime']];
        yield 'datetime, stored' => [Column::TYPE_DATETIME, ['datetime'], ['datetime']];
        yield 'datetime, stored second' => [Column::TYPE_DATETIME, ['encrypt', 'datetime'], ['encrypt', 'datetime']];
        yield 'object, not stored' => [Column::TYPE_OBJECT, [], ['object']];
        yield 'object, stored' => [Column::TYPE_OBJECT, ['object'], ['object']];
    }

    /**
     * @param array<string> $stored
     * @param array<string> $expected
     */
    #[DataProvider('typeFilters')]
    public function testTheFilterOfATypeIsAppliedOnce(string $type, array $stored, array $expected): void
    {
        [$destination, $target] = $this->transferColumn(self::storedColumn($type, 0, $stored), $this->encryptingDatabase());

        $this->assertSame([], $this->errorMessages($target));
        $this->assertSame($expected, $this->physicalColumn($destination, 'secret')->filters);
    }

    public function testRowsOfAColumnWithAFilterTheDestinationDoesNotKnowAreRefused(): void
    {
        $source = $this->sourceDatabase(Text::class, 2048);
        $source->getAuthorization()->skip(fn (): UtopiaDocument => $source->updateDocument(
            'attributes',
            $this->attributeDocument($source)->getId(),
            new UtopiaDocument(['filters' => ['encrypt', 'fromAnotherServer']]),
        ));
        $destination = $this->encryptingDatabase();

        $target = $this->migrate($source, $destination);

        $this->assertSame(['Filter: fromAnotherServer not found'], $this->errorMessages($target));
        $rows = $this->rowsCollection($destination);
        $this->assertSame(0, $destination->getAuthorization()->skip(static fn (): int => $destination->count($rows)), 'No row may be stored without its filters.');
    }

    /**
     * @return iterable<string, array{array<string>, array<string>}>
     */
    public static function otherFilters(): iterable
    {
        yield 'only the source has one' => [['encrypt'], ['json', 'encrypt']];
        yield 'only the destination has one' => [['json', 'encrypt'], ['encrypt']];
        yield 'in another order' => [['json', 'encrypt'], ['encrypt', 'json']];
    }

    /**
     * @param array<string> $deployed
     * @param array<string> $wanted
     */
    #[DataProvider('otherFilters')]
    public function testAnOverwriteKeepsAColumnThatOnlyDiffersInOtherFilters(array $deployed, array $wanted): void
    {
        $database = $this->encryptingDatabase();
        $this->transferColumn(self::storedColumn(Column::TYPE_STRING, 1024, $deployed), $database, OnDuplicate::Fail, self::OLDER_UPDATED_AT);
        $this->addRow($database);
        $raw = $this->rawValue($database);
        $this->assertNotNull($raw);

        [, $target] = $this->transferColumn(self::storedColumn(Column::TYPE_STRING, 2048, $wanted), $database, OnDuplicate::Overwrite, self::NEWER_UPDATED_AT);

        $this->assertSame([], $this->errorMessages($target));
        $this->assertSame(2048, $this->physicalColumn($database, 'secret')->size);
        $this->assertSame($deployed, $this->physicalColumn($database, 'secret')->filters);
        $this->assertSame($deployed, $this->attributeDocument($database)->getAttribute('filters'), 'The metadata must match the table.');
        $this->assertSame($raw, $this->rawValue($database), 'The row was written before the overwrite: a recreated column would have lost its value.');
    }

    /**
     * @return iterable<string, array{string, int, bool, int}>
     */
    public static function oldArchives(): iterable
    {
        yield 'source newer, same column' => [self::NEWER_UPDATED_AT, 1024, false, 1024];
        yield 'source newer, updated column' => [self::NEWER_UPDATED_AT, 2048, false, 2048];
        yield 'source newer, column that has to be recreated' => [self::NEWER_UPDATED_AT, 2048, true, 2048];
        yield 'source older, same column' => [self::OLDER_UPDATED_AT, 1024, false, 1024];
        yield 'source older, updated column' => [self::OLDER_UPDATED_AT, 2048, false, 1024];
    }

    /**
     * An archive written before columns kept their filters has an empty list for an encrypted column too.
     */
    #[DataProvider('oldArchives')]
    public function testAnOldArchiveKeepsTheEncryptionOfAnExistingColumn(string $updatedAt, int $size, bool $recreated, int $expected): void
    {
        $database = $this->encryptingDatabase();
        $this->transferColumn(
            static fn (Table $table): Column => AppwriteSource::getColumn(
                $table,
                self::columnPayload(Column::TYPE_STRING, 1024, ['encrypt' => true, 'array' => $recreated]),
            ),
            $database,
            OnDuplicate::Fail,
            $updatedAt === self::NEWER_UPDATED_AT ? self::OLDER_UPDATED_AT : self::NEWER_UPDATED_AT,
        );
        if (!$recreated) {
            $this->addRow($database);
        }

        [, $target] = $this->transferColumn(self::oldArchive($size), $database, OnDuplicate::Overwrite, $updatedAt);

        $this->assertSame([], $this->errorMessages($target));
        $this->assertSame($expected, $this->physicalColumn($database, 'secret')->size);
        if (!$recreated) {
            // Written before the overwrite: a recreated column would have lost its value.
            $this->assertEncrypted($database);
        }
        $this->addRow($database, 'later');
        $this->assertEncrypted($database, 'later');
    }

    public function testRowsWrittenAfterAnOverwriteAreEncrypted(): void
    {
        [$source] = $this->transferColumn(self::storedColumn(Column::TYPE_STRING, 1024, []), $this->encryptingDatabase());
        $this->addRow($source, 'later');
        [$destination] = $this->transferColumn(self::storedColumn(Column::TYPE_STRING, 1024, ['encrypt']), $this->encryptingDatabase(), updatedAt: self::OLDER_UPDATED_AT);
        $this->addRow($destination);
        $this->transferColumn(self::storedColumn(Column::TYPE_STRING, 1024, []), $destination, OnDuplicate::Overwrite, self::NEWER_UPDATED_AT);

        $target = $this->migrate($source, $destination, OnDuplicate::Skip);

        $this->assertSame([], $this->errorMessages($target));
        $this->assertEncrypted($destination);
        $this->assertEncrypted($destination, 'later');
    }

    /**
     * @return callable(Table): Column
     */
    private static function oldArchive(int $size): callable
    {
        return static function (Table $table) use ($size): Column {
            $product = \json_encode($table, JSON_THROW_ON_ERROR);
            $line = <<<JSON
                {"description":"","key":"secret","table":{$product},"type":"string","size":{$size},"required":false,"default":null,"array":false,"signed":true,"format":"","formatOptions":[],"filters":[],"options":[],"createdAt":"2020-01-01T00:00:00.000+00:00","updatedAt":"2020-01-01T00:00:00.000+00:00"}
                JSON;
            /** @var array{key: string, required: bool, default: ?string, array: bool, size: int, format: string, createdAt: string, updatedAt: string, filters?: array<string>} $archived */
            $archived = \json_decode($line, true, flags: JSON_THROW_ON_ERROR);

            return Text::fromArray($archived);
        };
    }

    /**
     * @param array<string> $filters
     * @return callable(Table): Column
     */
    private static function storedColumn(string $type, int $size, array $filters): callable
    {
        return static fn (Table $table): Column => AppwriteSource::getColumn(
            $table,
            new UtopiaDocument(self::columnPayload($type, $size, ['filters' => $filters])),
        );
    }

    /**
     * @param class-string<Text|Varchar|RegularText|MediumText|LongText> $class
     * @param bool $hasFilters whether the archive holds the field at all
     */
    private static function restore(string $class, Column $column, bool $hasFilters = true): Column
    {
        /** @var array{key: string, required: bool, default: ?string, array: bool, size: int, format: string, createdAt: string, updatedAt: string, filters?: array<string>} $archived */
        $archived = \json_decode(\json_encode($column, JSON_THROW_ON_ERROR), true, flags: JSON_THROW_ON_ERROR);
        if (!$hasFilters) {
            unset($archived['filters']);
        }

        return $class::fromArray($archived);
    }

    private function assertEncrypted(UtopiaDatabase $database, string $row = 'row'): void
    {
        $this->assertSame(['encrypt'], $this->attributeDocument($database)->getAttribute('filters'), 'The column must be listed as encrypted.');
        $this->assertSame(['encrypt'], $this->physicalColumn($database, 'secret')->filters, 'The table must encrypt what is written to the column.');

        $this->assertSame(EnvelopeCodec::PREFIX . \base64_encode(self::VALUE), $this->rawValue($database, $row), 'The stored value must be an envelope.');
        $this->assertSame(self::VALUE, $this->document($database, $this->rowsCollection($database), $row)->getAttribute('secret'));
    }

    private function rawValue(UtopiaDatabase $database, string $row = 'row'): mixed
    {
        $rows = $this->rowsCollection($database);

        return $database->skipFilters(fn (): UtopiaDocument => $this->document($database, $rows, $row), ['json', 'encrypt'])->getAttribute('secret');
    }

    private function encryptingDatabase(): UtopiaDatabase
    {
        return $this->projectDatabase()->setFilters((new Registry())->register(new EnvelopeCodec()));
    }

    /**
     * A project holding one table with an encrypted column and one row.
     *
     * @param class-string<Column> $class
     */
    private function sourceDatabase(string $class, int $size): UtopiaDatabase
    {
        [$database] = $this->transferColumn(
            static fn (Table $table): Column => new $class('secret', $table, size: $size),
            $this->encryptingDatabase(),
        );

        $database->getAuthorization()->skip(function () use ($database): void {
            $database->updateAttribute($this->rowsCollection($database), 'secret', new AttributeUpdate(filters: ['encrypt']));
            $database->updateDocument('attributes', $this->attributeDocument($database)->getId(), new UtopiaDocument(['filters' => ['encrypt']]));
        });
        $this->addRow($database);

        return $database;
    }

    private function migrate(UtopiaDatabase $source, UtopiaDatabase $destination, OnDuplicate $onDuplicate = OnDuplicate::Fail): AppwriteDestination
    {
        $target = $this->destination($destination, $onDuplicate);

        $transfer = new Transfer(
            new AppwriteSource(
                'source-project',
                'http://example.test/v1',
                'test-key',
                static fn (): UtopiaDatabase => $source,
                AppwriteSource::SOURCE_DATABASE,
                $source,
            ),
            $target,
        );
        $source->getAuthorization()->skip(static fn () => $destination->getAuthorization()->skip(static fn () => $transfer->run(
            [Resource::TYPE_DATABASE, Resource::TYPE_TABLE, Resource::TYPE_COLUMN, Resource::TYPE_ROW],
            static function (): void {
            },
        )));

        return $target;
    }

    private function addRow(UtopiaDatabase $database, string $id = 'row', string $value = self::VALUE): void
    {
        $database->getAuthorization()->skip(fn (): UtopiaDocument => $database->createDocument($this->rowsCollection($database), new UtopiaDocument([
            '$id' => $id,
            '$permissions' => [],
            'secret' => $value,
        ])));
    }

    private function rowsCollection(UtopiaDatabase $database): string
    {
        $shop = $this->document($database, 'databases', 'shop');
        $table = $this->document($database, 'database_' . $shop->getSequence(), 'products');

        return 'database_' . $shop->getSequence() . '_collection_' . $table->getSequence();
    }

    /**
     * @param array<string, mixed> $overrides
     * @return array<string, mixed>
     */
    private static function columnPayload(string $type, int $size, array $overrides): array
    {
        return \array_merge([
            'key' => 'secret',
            'type' => $type,
            'size' => $size,
            'required' => false,
            'default' => null,
            'array' => false,
        ], $overrides);
    }
}
