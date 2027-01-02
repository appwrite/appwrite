<?php

declare(strict_types=1);

namespace Tests\Unit\Database;

use Appwrite\Database\Changelog;
use PDO;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None as NoCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Exception\Structure;
use Utopia\Database\Index;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;

final class ChangelogTest extends TestCase
{
    private Database $database;

    protected function setUp(): void
    {
        $adapter = new SQLite(new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]));

        $this->database = new Database($adapter, new Cache(new NoCache()))
            ->setDatabase('appwrite')
            ->setNamespace('changelog')
            ->setAuthorization(new Authorization()->disable());
        $this->database->create();
    }

    public function testTheLogIsCreatedWithItsIndexes(): void
    {
        $this->create(Changelog::attributes());

        $indexes = [];
        foreach ($this->database->getCollection(Changelog::COLLECTION)->getAttribute('indexes') as $index) {
            $indexes[$index->getId()] = $index->getAttribute('attributes');
        }

        $this->assertSame([
            'collection_document' => ['collectionId', 'documentId'],
            'type_sequence' => ['type', '$sequence'],
            'type_collection_document' => ['type', 'collectionId', 'documentId'],
        ], $indexes);
    }

    public function testAnEntryPointsToItsRow(): void
    {
        $entry = Changelog::entry('users', 'user1', Changelog::OPERATION_UPDATE, '2026-01-01T00:00:00.000+00:00', Changelog::TYPE_ROTATION)->getArrayCopy();
        unset($entry['$id']);

        $this->assertSame([
            '$permissions' => [],
            'collectionId' => 'users',
            'documentId' => 'user1',
            'operation' => 'update',
            'documentUpdatedAt' => '2026-01-01T00:00:00.000+00:00',
            'type' => 'rotation',
        ], $entry);
    }

    public function testADeletedRowHasNoUpdateTime(): void
    {
        $entry = Changelog::entry('users', 'user1', Changelog::OPERATION_DELETE, null);

        $this->assertSame('', $entry->getAttribute('documentUpdatedAt'));
    }

    public function testAnEntryIsAMigrationUnlessItSaysOtherwise(): void
    {
        $this->create(Changelog::attributes());

        $migration = Changelog::entry('users', 'user1', Changelog::OPERATION_CREATE, null);
        $this->assertArrayNotHasKey('type', $migration->getArrayCopy());

        $this->database->createDocument(Changelog::COLLECTION, $migration);
        $this->database->createDocument(Changelog::COLLECTION, Changelog::entry('users', 'user2', Changelog::OPERATION_CREATE, null, Changelog::TYPE_ROTATION));

        // Read back from the table: the filter only finds a type that was saved
        $this->assertSame(['user1'], $this->rows(Changelog::TYPE_MIGRATION));
        $this->assertSame(['user2'], $this->rows(Changelog::TYPE_ROTATION));
    }

    public function testALogWithoutTheTypeTakesOnlyMigrations(): void
    {
        $this->createWithoutType();

        $this->database->createDocument(Changelog::COLLECTION, Changelog::entry('users', 'user1', Changelog::OPERATION_CREATE, null));
        $this->assertSame(1, $this->database->count(Changelog::COLLECTION));

        $this->expectException(Structure::class);
        $this->database->createDocument(Changelog::COLLECTION, Changelog::entry('users', 'user2', Changelog::OPERATION_CREATE, null, Changelog::TYPE_ROTATION));
    }

    public function testFilteringALogWithoutTheTypeFails(): void
    {
        $this->createWithoutType();
        $this->database->createDocument(Changelog::COLLECTION, Changelog::entry('users', 'user1', Changelog::OPERATION_CREATE, null));

        // An error, not an empty page: a reader must not take the log for drained
        $this->expectException(QueryException::class);
        $this->database->find(Changelog::COLLECTION, [Changelog::filter(Changelog::TYPE_MIGRATION)]);
    }

    public function testEachTypeIsReadCountedAndDeletedAlone(): void
    {
        $this->create(Changelog::attributes());

        foreach (['user1', 'user2', 'user3'] as $id) {
            $this->database->createDocument(Changelog::COLLECTION, Changelog::entry('users', $id, Changelog::OPERATION_UPDATE, null));
            $this->database->createDocument(Changelog::COLLECTION, Changelog::entry('users', $id, Changelog::OPERATION_UPDATE, null, Changelog::TYPE_ROTATION));
        }

        $this->assertSame(['user1', 'user2', 'user3'], $this->rows(Changelog::TYPE_ROTATION));
        $this->assertSame(3, $this->database->count(Changelog::COLLECTION, [Changelog::filter(Changelog::TYPE_ROTATION)]));

        $this->assertSame(3, $this->database->deleteDocuments(Changelog::COLLECTION, [Changelog::filter(Changelog::TYPE_ROTATION)]));

        $this->assertSame([], $this->rows(Changelog::TYPE_ROTATION));
        $this->assertSame(['user1', 'user2', 'user3'], $this->rows(Changelog::TYPE_MIGRATION));
    }

    /**
     * @param array<Attribute> $attributes
     * @param array<Index>|null $indexes
     */
    private function create(array $attributes, ?array $indexes = null): void
    {
        $this->database->createCollection(Collection::create(
            id: Changelog::COLLECTION,
            attributes: $attributes,
            indexes: $indexes ?? Changelog::indexes(),
        ));
    }

    /**
     * A log created before entries had a type.
     */
    private function createWithoutType(): void
    {
        $this->create(
            \array_values(\array_filter(Changelog::attributes(), static fn (Attribute $attribute): bool => $attribute->key !== 'type')),
            [Index::key(Changelog::INDEX, Changelog::KEYS)],
        );
    }

    /**
     * @return array<string> Document IDs of the entries of a type, in the order they were written
     */
    private function rows(string $type): array
    {
        return \array_map(
            static fn (Document $entry): string => $entry->getAttribute('documentId'),
            $this->database->find(Changelog::COLLECTION, [Changelog::filter($type), Query::orderAsc('$sequence')]),
        );
    }
}
