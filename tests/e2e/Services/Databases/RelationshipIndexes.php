<?php

namespace Tests\E2E\Services\Databases;

use Appwrite\Extend\Exception;
use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Database\RelationshipType;
use Utopia\Query\Schema\ColumnType;
use Utopia\Query\Schema\IndexType;

trait RelationshipIndexes
{
    public function testCreateUniqueIndexOnRelationship(): void
    {
        $this->relationshipIndexSkipUnlessSupported();

        $databaseId = $this->setupDatabase()['databaseId'];
        $ordersId = $this->relationshipIndexCreateContainer($databaseId, 'Orders');
        $linesId = $this->relationshipIndexCreateContainer($databaseId, 'Lines');

        $this->relationshipIndexCreateString($databaseId, $ordersId, 'name', true);
        $this->relationshipIndexCreateString($databaseId, $linesId, 'sku', true);
        $this->relationshipIndexCreateRelationship($databaseId, $linesId, $ordersId, RelationshipType::ManyToOne, 'order');

        $this->waitForAttribute($databaseId, $ordersId, 'name');
        $this->waitForAttribute($databaseId, $linesId, 'sku');
        $this->waitForAttribute($databaseId, $linesId, 'order');

        $orderA = $this->relationshipIndexCreateRecord($databaseId, $ordersId, ['name' => 'A']);
        $orderB = $this->relationshipIndexCreateRecord($databaseId, $ordersId, ['name' => 'B']);
        $this->assertSame(201, $orderA['headers']['status-code'], 'order A is created');
        $this->assertSame(201, $orderB['headers']['status-code'], 'order B is created');

        $index = $this->relationshipIndexCreateIndex($databaseId, $linesId, 'order_sku', IndexType::Unique, ['order', 'sku']);
        $this->assertSame(202, $index['headers']['status-code'], 'a unique index may cover a many-to-one relationship, which stores its column on the child: ' . ($index['body']['message'] ?? ''));
        $this->waitForIndex($databaseId, $linesId, 'order_sku');

        $first = $this->relationshipIndexCreateRecord($databaseId, $linesId, ['order' => $orderA['body']['$id'], 'sku' => 'apple']);
        $this->assertSame(201, $first['headers']['status-code'], 'the first line for order A and apple is created: ' . ($first['body']['message'] ?? ''));

        $duplicate = $this->relationshipIndexCreateRecord($databaseId, $linesId, ['order' => $orderA['body']['$id'], 'sku' => 'apple']);
        $this->assertSame(409, $duplicate['headers']['status-code'], 'a second line for order A and apple breaks the unique index');
        $this->assertSame($this->getUniqueConstraintException(), $duplicate['body']['type'], 'the duplicate line reports a unique constraint violation');

        $otherOrder = $this->relationshipIndexCreateRecord($databaseId, $linesId, ['order' => $orderB['body']['$id'], 'sku' => 'apple']);
        $this->assertSame(201, $otherOrder['headers']['status-code'], 'apple on order B is a different pair: ' . ($otherOrder['body']['message'] ?? ''));

        $otherSku = $this->relationshipIndexCreateRecord($databaseId, $linesId, ['order' => $orderA['body']['$id'], 'sku' => 'pear']);
        $this->assertSame(201, $otherSku['headers']['status-code'], 'pear on order A is a different pair: ' . ($otherSku['body']['message'] ?? ''));
    }

    public function testCreateIndexOnRelationshipWithoutColumn(): void
    {
        $this->relationshipIndexSkipUnlessSupported();

        $databaseId = $this->setupDatabase()['databaseId'];
        $authorsId = $this->relationshipIndexCreateContainer($databaseId, 'Authors');
        $booksId = $this->relationshipIndexCreateContainer($databaseId, 'Books');
        $tagsId = $this->relationshipIndexCreateContainer($databaseId, 'Tags');
        $peopleId = $this->relationshipIndexCreateContainer($databaseId, 'People');
        $passportsId = $this->relationshipIndexCreateContainer($databaseId, 'Passports');

        $this->relationshipIndexCreateRelationship($databaseId, $authorsId, $booksId, RelationshipType::OneToMany, 'books');
        $this->relationshipIndexCreateRelationship($databaseId, $booksId, $tagsId, RelationshipType::ManyToMany, 'tags');
        $this->relationshipIndexCreateRelationship($databaseId, $peopleId, $passportsId, RelationshipType::OneToOne, 'passport', 'person');

        $this->waitForAttribute($databaseId, $authorsId, 'books');
        $this->waitForAttribute($databaseId, $booksId, 'tags');
        $this->waitForAttribute($databaseId, $peopleId, 'passport');
        $this->waitForAttribute($databaseId, $passportsId, 'person');

        $oneToManyParent = $this->relationshipIndexCreateIndex($databaseId, $authorsId, 'books_key', IndexType::Key, ['books']);
        $this->assertSame(400, $oneToManyParent['headers']['status-code'], 'the parent of a one-to-many relationship stores no column to index');
        $this->assertSame($this->relationshipIndexInvalidTypeException(), $oneToManyParent['body']['type'], 'indexing the parent of a one-to-many relationship reports an invalid type');

        $manyToMany = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'tags_key', IndexType::Key, ['tags']);
        $this->assertSame(400, $manyToMany['headers']['status-code'], 'a many-to-many relationship stores its links in a junction, not a column');
        $this->assertSame($this->relationshipIndexInvalidTypeException(), $manyToMany['body']['type'], 'indexing a many-to-many relationship reports an invalid type');

        $oneToOneChild = $this->relationshipIndexCreateIndex($databaseId, $passportsId, 'person_key', IndexType::Key, ['person']);
        $this->assertSame(202, $oneToOneChild['headers']['status-code'], 'the child of a two-way one-to-one relationship stores a column to index: ' . ($oneToOneChild['body']['message'] ?? ''));
        $this->waitForIndex($databaseId, $passportsId, 'person_key');
    }

    public function testDeleteRelationshipRemovesItsIndexes(): void
    {
        $this->relationshipIndexSkipUnlessSupported();

        $databaseId = $this->setupDatabase()['databaseId'];
        $authorsId = $this->relationshipIndexCreateContainer($databaseId, 'Authors');
        $booksId = $this->relationshipIndexCreateContainer($databaseId, 'Books');
        $publishersId = $this->relationshipIndexCreateContainer($databaseId, 'Publishers');

        $this->relationshipIndexCreateString($databaseId, $booksId, 'title', false);
        $this->relationshipIndexCreateRelationship($databaseId, $authorsId, $booksId, RelationshipType::OneToMany, 'books', 'author');
        $this->relationshipIndexCreateRelationship($databaseId, $booksId, $publishersId, RelationshipType::ManyToOne, 'publisher');

        $this->waitForAttribute($databaseId, $authorsId, 'books');
        $this->waitForAttribute($databaseId, $booksId, 'author');
        $this->waitForAttribute($databaseId, $booksId, 'publisher');
        $this->waitForAttribute($databaseId, $booksId, 'title');

        $authorIndex = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'author_key', IndexType::Key, ['author']);
        $this->assertSame(202, $authorIndex['headers']['status-code'], 'the child of a two-way one-to-many relationship stores a column to index: ' . ($authorIndex['body']['message'] ?? ''));
        $publisherIndex = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'publisher_key', IndexType::Unique, ['publisher']);
        $this->assertSame(202, $publisherIndex['headers']['status-code'], 'the child of a many-to-one relationship stores a column to index: ' . ($publisherIndex['body']['message'] ?? ''));
        $this->waitForIndex($databaseId, $booksId, 'author_key');
        $this->waitForIndex($databaseId, $booksId, 'publisher_key');

        $books = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $authorsId, '', 'books'), $this->relationshipIndexHeaders());
        $this->assertSame(204, $books['headers']['status-code'], 'the one-to-many relationship is deleted from its parent side');
        $publisher = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $booksId, '', 'publisher'), $this->relationshipIndexHeaders());
        $this->assertSame(204, $publisher['headers']['status-code'], 'the many-to-one relationship is deleted');

        $this->assertEventually(function () use ($databaseId, $booksId): void {
            $indexes = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $booksId), $this->relationshipIndexHeaders());
            $this->assertSame(200, $indexes['headers']['status-code'], 'the indexes of books are listed');

            $keys = \array_column($indexes['body']['indexes'], 'key');
            $this->assertNotContains('author_key', $keys, 'deleting the relationship from the parent side removes the index on its two-way key');
            $this->assertNotContains('publisher_key', $keys, 'deleting the relationship removes the index on its key');
        }, 120000, 500);

        $titleIndex = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'publisher_key', IndexType::Unique, ['title']);
        $this->assertSame(202, $titleIndex['headers']['status-code'], 'the key of a pruned index is free to reuse: ' . ($titleIndex['body']['message'] ?? ''));
        $this->waitForIndex($databaseId, $booksId, 'publisher_key');

        foreach (['Dune', 'Emma'] as $title) {
            $book = $this->relationshipIndexCreateRecord($databaseId, $booksId, ['title' => $title]);
            $this->assertSame(201, $book['headers']['status-code'], "the book {$title} is created: " . ($book['body']['message'] ?? ''));
        }

        $duplicate = $this->relationshipIndexCreateRecord($databaseId, $booksId, ['title' => 'Dune']);
        $this->assertSame(409, $duplicate['headers']['status-code'], 'the reused unique index rejects a second Dune');
        $this->assertSame($this->getUniqueConstraintException(), $duplicate['body']['type'], 'the second Dune reports a unique constraint violation');
    }

    private function relationshipIndexSkipUnlessSupported(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('Relationships are not supported by this database adapter');
        }

        if ($this->getSide() !== 'server') {
            $this->markTestSkipped('Schema changes need an API key');
        }
    }

    private function relationshipIndexInvalidTypeException(): string
    {
        return $this->getSchemaResource() === 'columns'
            ? Exception::COLUMN_TYPE_INVALID
            : Exception::ATTRIBUTE_TYPE_INVALID;
    }

    /**
     * @return array<string, string>
     */
    private function relationshipIndexHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
    }

    private function relationshipIndexCreateContainer(string $databaseId, string $name): string
    {
        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $this->relationshipIndexHeaders(), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => $name,
        ]);
        $this->assertSame(201, $container['headers']['status-code'], "{$name} is created: " . ($container['body']['message'] ?? ''));

        return $container['body']['$id'];
    }

    private function relationshipIndexCreateString(string $databaseId, string $containerId, string $key, bool $required): void
    {
        $attribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId, ColumnType::String->value), $this->relationshipIndexHeaders(), [
            'key' => $key,
            'size' => 64,
            'required' => $required,
        ]);
        $this->assertSame(202, $attribute['headers']['status-code'], "{$key} is created: " . ($attribute['body']['message'] ?? ''));
    }

    private function relationshipIndexCreateRelationship(string $databaseId, string $containerId, string $relatedId, RelationshipType $type, string $key, ?string $twoWayKey = null): void
    {
        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId, ColumnType::Relationship->value), $this->relationshipIndexHeaders(), \array_filter([
            $this->getRelatedIdParam() => $relatedId,
            'type' => $type->value,
            'key' => $key,
            'twoWay' => $twoWayKey !== null,
            'twoWayKey' => $twoWayKey,
        ], static fn (mixed $value): bool => $value !== null));
        $this->assertSame(202, $relationship['headers']['status-code'], "the {$type->value} relationship {$key} is created: " . ($relationship['body']['message'] ?? ''));
    }

    /**
     * @param list<string> $attributes
     * @return array<string, mixed>
     */
    private function relationshipIndexCreateIndex(string $databaseId, string $containerId, string $key, IndexType $type, array $attributes): array
    {
        return $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $this->relationshipIndexHeaders(), [
            'key' => $key,
            'type' => $type->value,
            $this->getIndexAttributesParam() => $attributes,
        ]);
    }

    /**
     * @param array<string, mixed> $data
     * @return array<string, mixed>
     */
    private function relationshipIndexCreateRecord(string $databaseId, string $containerId, array $data): array
    {
        return $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $this->relationshipIndexHeaders(), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => $data,
        ]);
    }
}
