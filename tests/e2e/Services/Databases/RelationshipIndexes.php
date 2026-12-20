<?php

namespace Tests\E2E\Services\Databases;

use Appwrite\Extend\Exception;
use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Database\RelationshipType;
use Utopia\Query\OrderDirection;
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
        $shelvesId = $this->relationshipIndexCreateContainer($databaseId, 'Shelves');
        $peopleId = $this->relationshipIndexCreateContainer($databaseId, 'People');
        $passportsId = $this->relationshipIndexCreateContainer($databaseId, 'Passports');

        $this->relationshipIndexCreateString($databaseId, $booksId, 'title', false);
        $this->relationshipIndexCreateRelationship($databaseId, $authorsId, $booksId, RelationshipType::OneToMany, 'books');
        $this->relationshipIndexCreateRelationship($databaseId, $booksId, $tagsId, RelationshipType::ManyToMany, 'tags');
        $this->relationshipIndexCreateRelationship($databaseId, $booksId, $shelvesId, RelationshipType::ManyToOne, 'shelf', 'books');
        $this->relationshipIndexCreateRelationship($databaseId, $peopleId, $passportsId, RelationshipType::OneToOne, 'passport', 'person');

        $this->waitForAttribute($databaseId, $authorsId, 'books');
        $this->waitForAttribute($databaseId, $booksId, 'title');
        $this->waitForAttribute($databaseId, $booksId, 'tags');
        $this->waitForAttribute($databaseId, $booksId, 'shelf');
        $this->waitForAttribute($databaseId, $shelvesId, 'books');
        $this->waitForAttribute($databaseId, $peopleId, 'passport');
        $this->waitForAttribute($databaseId, $passportsId, 'person');

        $oneToManyParent = $this->relationshipIndexCreateIndex($databaseId, $authorsId, 'parent_index', IndexType::Key, ['books']);
        $this->assertSame(400, $oneToManyParent['headers']['status-code'], 'the parent of a one-to-many relationship stores no column to index');
        $this->assertSame($this->relationshipIndexInvalidException(), $oneToManyParent['body']['type'], 'indexing the parent of a one-to-many relationship reports an invalid index');
        $this->assertStringContainsString('books', $oneToManyParent['body']['message'], 'the rejection names the one-to-many relationship');

        $manyToMany = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'junction_index', IndexType::Key, ['tags']);
        $this->assertSame(400, $manyToMany['headers']['status-code'], 'a many-to-many relationship stores its links in a junction, not a column');
        $this->assertSame($this->relationshipIndexInvalidException(), $manyToMany['body']['type'], 'indexing a many-to-many relationship reports an invalid index');
        $this->assertStringContainsString('tags', $manyToMany['body']['message'], 'the rejection names the many-to-many relationship');

        $trailingManyToMany = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'composite_index', IndexType::Key, ['title', 'tags']);
        $this->assertSame(400, $trailingManyToMany['headers']['status-code'], 'a many-to-many relationship is rejected in any position of a multi-key index');
        $this->assertSame($this->relationshipIndexInvalidException(), $trailingManyToMany['body']['type'], 'a many-to-many relationship after another key reports an invalid index');
        $this->assertStringContainsString('tags', $trailingManyToMany['body']['message'], 'the rejection names the trailing many-to-many relationship');

        $manyToOneChild = $this->relationshipIndexCreateIndex($databaseId, $shelvesId, 'child_index', IndexType::Key, ['books']);
        $this->assertSame(400, $manyToOneChild['headers']['status-code'], 'the child of a two-way many-to-one relationship stores no column to index');
        $this->assertSame($this->relationshipIndexInvalidException(), $manyToOneChild['body']['type'], 'indexing the child of a two-way many-to-one relationship reports an invalid index');
        $this->assertStringContainsString('books', $manyToOneChild['body']['message'], 'the rejection names the many-to-one relationship');

        $oneToOneChild = $this->relationshipIndexCreateIndex($databaseId, $passportsId, 'person_key', IndexType::Key, ['person'], [OrderDirection::Desc]);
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

        $authorIndex = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'author_key', IndexType::Key, ['author'], [OrderDirection::Desc]);
        $this->assertSame(202, $authorIndex['headers']['status-code'], 'the child of a two-way one-to-many relationship stores a column to index: ' . ($authorIndex['body']['message'] ?? ''));
        $publisherIndex = $this->relationshipIndexCreateIndex($databaseId, $booksId, 'publisher_key', IndexType::Unique, ['publisher'], [OrderDirection::Desc]);
        $this->assertSame(202, $publisherIndex['headers']['status-code'], 'the child of a many-to-one relationship stores a column to index: ' . ($publisherIndex['body']['message'] ?? ''));
        $this->waitForIndex($databaseId, $booksId, 'author_key');
        $this->waitForIndex($databaseId, $booksId, 'publisher_key');

        $books = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $authorsId, '', 'books'), $this->getServerHeaders());
        $this->assertSame(204, $books['headers']['status-code'], 'the one-to-many relationship is deleted from its parent side');
        $this->relationshipIndexWaitForPrune($databaseId, $booksId, 'author', 'author_key');

        $publisher = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $booksId, '', 'publisher'), $this->getServerHeaders());
        $this->assertSame(204, $publisher['headers']['status-code'], 'the many-to-one relationship is deleted');
        $this->relationshipIndexWaitForPrune($databaseId, $booksId, 'publisher', 'publisher_key');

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

    public function testDeleteRelationshipDropsUniqueAndDuplicateIndexes(): void
    {
        $this->relationshipIndexSkipUnlessSupported();

        $databaseId = $this->setupDatabase()['databaseId'];
        $ordersId = $this->relationshipIndexCreateContainer($databaseId, 'Orders');
        $linesId = $this->relationshipIndexCreateContainer($databaseId, 'Lines');

        $this->relationshipIndexCreateString($databaseId, $linesId, 'sku', false);
        $this->relationshipIndexCreateRelationship($databaseId, $linesId, $ordersId, RelationshipType::ManyToOne, 'order');

        $this->waitForAttribute($databaseId, $linesId, 'sku');
        $this->waitForAttribute($databaseId, $linesId, 'order');

        foreach ([
            ['order_sku_unique', IndexType::Unique, ['order', 'sku'], []],
            ['order_sku_key', IndexType::Key, ['order', 'sku'], [OrderDirection::Desc, OrderDirection::Asc]],
            ['sku_key', IndexType::Key, ['sku'], []],
        ] as [$key, $type, $attributes, $orders]) {
            $index = $this->relationshipIndexCreateIndex($databaseId, $linesId, $key, $type, $attributes, $orders);
            $this->assertSame(202, $index['headers']['status-code'], "the {$type->value} index {$key} is created: " . ($index['body']['message'] ?? ''));
            $this->waitForIndex($databaseId, $linesId, $key);
        }

        $order = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $linesId, '', 'order'), $this->getServerHeaders());
        $this->assertSame(204, $order['headers']['status-code'], 'the many-to-one relationship is deleted');
        $this->relationshipIndexWaitForPrune($databaseId, $linesId, 'order', 'order_sku_unique');

        $attributesParam = $this->getIndexAttributesParam();
        $this->assertEventually(function () use ($databaseId, $linesId, $attributesParam): void {
            $indexes = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $linesId), $this->getServerHeaders());
            $this->assertSame(200, $indexes['headers']['status-code'], "the indexes of {$linesId} are listed");

            $definitions = \array_map(
                static fn (array $index): array => [$index['type'], $index[$attributesParam]],
                $indexes['body']['indexes'],
            );
            $this->assertSame([[IndexType::Key->value, ['sku']]], $definitions, 'the unique index is dropped rather than shrunk, and the shrunk key index leaves exactly one key index on sku');
        }, 120000, 500);

        foreach (['first', 'second'] as $line) {
            $record = $this->relationshipIndexCreateRecord($databaseId, $linesId, ['sku' => 'apple']);
            $this->assertSame(201, $record['headers']['status-code'], "the {$line} apple line is created because no unique index on sku is left: " . ($record['body']['message'] ?? ''));
        }
    }

    public function testDeleteRelatedCollectionRemovesRelationshipIndexes(): void
    {
        $this->relationshipIndexSkipUnlessSupported();

        $databaseId = $this->setupDatabase()['databaseId'];
        $ordersId = $this->relationshipIndexCreateContainer($databaseId, 'Orders');
        $linesId = $this->relationshipIndexCreateContainer($databaseId, 'Lines');

        $this->relationshipIndexCreateString($databaseId, $linesId, 'sku', false);
        $this->relationshipIndexCreateRelationship($databaseId, $linesId, $ordersId, RelationshipType::ManyToOne, 'order');

        $this->waitForAttribute($databaseId, $linesId, 'sku');
        $this->waitForAttribute($databaseId, $linesId, 'order');

        $index = $this->relationshipIndexCreateIndex($databaseId, $linesId, 'order_key', IndexType::Key, ['order'], [OrderDirection::Desc]);
        $this->assertSame(202, $index['headers']['status-code'], 'the parent of a many-to-one relationship stores a column to index: ' . ($index['body']['message'] ?? ''));
        $composite = $this->relationshipIndexCreateIndex($databaseId, $linesId, 'order_sku', IndexType::Key, ['order', 'sku']);
        $this->assertSame(202, $composite['headers']['status-code'], 'a relationship may lead a composite index: ' . ($composite['body']['message'] ?? ''));
        $this->waitForIndex($databaseId, $linesId, 'order_key');
        $this->waitForIndex($databaseId, $linesId, 'order_sku');

        $orders = $this->client->call(Client::METHOD_DELETE, $this->getContainerUrl($databaseId, $ordersId), $this->getServerHeaders());
        $this->assertSame(204, $orders['headers']['status-code'], 'the related ' . $this->relationshipIndexContainerNoun() . ' is deleted');

        $this->relationshipIndexWaitForPrune($databaseId, $linesId, 'order', 'order_key');

        $this->assertEventually(function () use ($databaseId, $linesId): void {
            $index = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $linesId, 'order_sku'), $this->getServerHeaders());
            $this->assertSame(200, $index['headers']['status-code'], 'the composite index outlives the relationship it covered');
            $this->assertSame(['sku'], $index['body'][$this->getIndexAttributesParam()], 'the composite index keeps only the attributes that still exist');
        }, 120000, 500);
    }

    public function testDeleteSelfReferencingRelationshipRemovesItsIndex(): void
    {
        $this->relationshipIndexSkipUnlessSupported();

        $databaseId = $this->setupDatabase()['databaseId'];
        $peopleId = $this->relationshipIndexCreateContainer($databaseId, 'People');

        $this->relationshipIndexCreateRelationship($databaseId, $peopleId, $peopleId, RelationshipType::OneToOne, 'partner', 'partnerOf');

        $this->waitForAttribute($databaseId, $peopleId, 'partner');
        $this->waitForAttribute($databaseId, $peopleId, 'partnerOf');

        $index = $this->relationshipIndexCreateIndex($databaseId, $peopleId, 'partner_index', IndexType::Key, ['partner', 'partnerOf']);
        $this->assertSame(202, $index['headers']['status-code'], 'both sides of a self-referencing two-way one-to-one relationship store a column to index: ' . ($index['body']['message'] ?? ''));
        $this->waitForIndex($databaseId, $peopleId, 'partner_index');

        $partner = $this->client->call(Client::METHOD_DELETE, $this->getSchemaUrl($databaseId, $peopleId, '', 'partner'), $this->getServerHeaders());
        $this->assertSame(204, $partner['headers']['status-code'], 'the self-referencing relationship is deleted from its parent side');
        $this->relationshipIndexWaitForPrune($databaseId, $peopleId, 'partner', 'partner_index');

        $partnerOf = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $peopleId, '', 'partnerOf'), $this->getServerHeaders());
        $this->assertSame(404, $partnerOf['headers']['status-code'], 'the two-way side partnerOf is removed with its parent');
    }

    private function relationshipIndexWaitForPrune(string $databaseId, string $containerId, string $key, string $indexKey): void
    {
        $this->assertEventually(function () use ($databaseId, $containerId, $key, $indexKey): void {
            $indexes = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $containerId), $this->getServerHeaders());
            $this->assertSame(200, $indexes['headers']['status-code'], "the indexes of {$containerId} are listed");
            $this->assertNotContains($indexKey, \array_column($indexes['body']['indexes'], 'key'), "the index {$indexKey} on the removed relationship {$key} is pruned");

            $relationship = $this->client->call(Client::METHOD_GET, $this->getSchemaUrl($databaseId, $containerId, '', $key), $this->getServerHeaders());
            $this->assertSame(404, $relationship['headers']['status-code'], "the relationship {$key} is removed from {$containerId}");
        }, 120000, 500);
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

    private function relationshipIndexInvalidException(): string
    {
        return $this->getSchemaResource() === 'columns'
            ? Exception::COLUMN_INDEX_INVALID
            : Exception::INDEX_INVALID;
    }

    private function relationshipIndexContainerNoun(): string
    {
        return $this->getSchemaResource() === 'columns' ? 'table' : 'collection';
    }

    private function relationshipIndexCreateContainer(string $databaseId, string $name): string
    {
        $container = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $this->getServerHeaders(), [
            $this->getContainerIdParam() => Id::unique(),
            'name' => $name,
        ]);
        $this->assertSame(201, $container['headers']['status-code'], "{$name} is created: " . ($container['body']['message'] ?? ''));

        return $container['body']['$id'];
    }

    private function relationshipIndexCreateString(string $databaseId, string $containerId, string $key, bool $required): void
    {
        $attribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId, ColumnType::String->value), $this->getServerHeaders(), [
            'key' => $key,
            'size' => 64,
            'required' => $required,
        ]);
        $this->assertSame(202, $attribute['headers']['status-code'], "{$key} is created: " . ($attribute['body']['message'] ?? ''));
    }

    private function relationshipIndexCreateRelationship(string $databaseId, string $containerId, string $relatedId, RelationshipType $type, string $key, ?string $twoWayKey = null): void
    {
        $relationship = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $containerId, ColumnType::Relationship->value), $this->getServerHeaders(), \array_filter([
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
     * @param list<OrderDirection> $orders
     * @return array<string, mixed>
     */
    private function relationshipIndexCreateIndex(string $databaseId, string $containerId, string $key, IndexType $type, array $attributes, array $orders = []): array
    {
        return $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $containerId), $this->getServerHeaders(), [
            'key' => $key,
            'type' => $type->value,
            $this->getIndexAttributesParam() => $attributes,
            'orders' => \array_map(static fn (OrderDirection $order): string => $order->value, $orders),
        ]);
    }

    /**
     * @param array<string, mixed> $data
     * @return array<string, mixed>
     */
    private function relationshipIndexCreateRecord(string $databaseId, string $containerId, array $data): array
    {
        return $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $containerId), $this->getServerHeaders(), [
            $this->getRecordIdParam() => Id::unique(),
            'data' => $data,
        ]);
    }
}
