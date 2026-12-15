<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Database;

use Appwrite\Extend\Exception;
use Appwrite\Utopia\Database\StaticList;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Document;
use Utopia\Database\Query;

final class StaticListTest extends TestCase
{
    private StaticList $list;

    public function setUp(): void
    {
        $documents = [];
        foreach (['delta', 'alpha', 'echo', 'charlie', 'bravo'] as $index => $name) {
            $documents[] = new Document([
                '$id' => $name,
                'name' => $name,
                'tags' => $index % 2 === 0 ? ['even'] : ['odd'],
            ]);
        }

        // More than the database's default page of 25, to prove a list without a limit is whole.
        for ($i = 0; $i < 30; $i++) {
            $documents[] = new Document(['$id' => "extra{$i}", 'name' => "zulu{$i}", 'tags' => ['extra']]);
        }

        $this->list = new StaticList('items', [
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'tags', size: 128, array: true),
        ], $documents);
    }

    /**
     * @param array<Document> $documents
     * @return list<string>
     */
    private function ids(array $documents): array
    {
        return \array_map(fn (Document $document): string => $document->getId(), \array_values($documents));
    }

    public function testWithoutQueriesReturnsEveryItem(): void
    {
        ['documents' => $documents, 'total' => $total] = $this->list->find([], true);

        $this->assertCount(35, $documents);
        $this->assertSame(35, $total);
    }

    public function testFilters(): void
    {
        ['documents' => $documents, 'total' => $total] = $this->list->find([
            Query::containsAny('tags', ['even'])->toString(),
        ], true);

        $this->assertSame(['delta', 'echo', 'bravo'], $this->ids($documents));
        $this->assertSame(3, $total);
    }

    public function testOrdersAndPages(): void
    {
        $filter = Query::notContains('tags', ['extra'])->toString();

        ['documents' => $documents, 'total' => $total] = $this->list->find([
            $filter,
            Query::orderAsc('name')->toString(),
            Query::limit(2)->toString(),
            Query::offset(1)->toString(),
        ], true);

        $this->assertSame(['bravo', 'charlie'], $this->ids($documents));
        $this->assertSame(5, $total);

        ['documents' => $documents] = $this->list->find([
            $filter,
            Query::orderAsc('name')->toString(),
            Query::cursorAfter(new Document(['$id' => 'charlie']))->toString(),
        ], false);

        $this->assertSame(['delta', 'echo'], $this->ids($documents));
    }

    public function testTotalCanBeSkipped(): void
    {
        ['total' => $total] = $this->list->find([], false);

        $this->assertSame(0, $total);
    }

    public function testUnknownCursor(): void
    {
        $this->expectException(Exception::class);
        $this->expectExceptionMessage("Document 'missing' in 'items' for the 'cursor' value not found.");

        $this->list->find([Query::cursorAfter(new Document(['$id' => 'missing']))->toString()], true);
    }
}
