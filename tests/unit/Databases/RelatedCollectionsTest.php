<?php

declare(strict_types=1);

namespace Tests\Unit\Databases;

use Appwrite\Databases\RelatedCollections;
use Appwrite\Extend\Exception;
use Iterator;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;

/**
 * `posts` relates to `authors`, which relates to `publishers`. Each test disables some of them.
 */
final class RelatedCollectionsTest extends TestCase
{
    /**
     * @param  list<string>  $disabled
     */
    #[DataProvider('queries')]
    public function testQueriesThatReachADisabledCollectionAreRefused(Query $query, array $disabled, ?string $refused): void
    {
        $this->assertRefusal($refused, fn (RelatedCollections $related) => $related->assertQueries($this->collection('posts'), [$query]), $disabled);
    }

    /**
     * @return Iterator<string, array{Query, list<string>, ?string}>
     */
    public static function queries(): Iterator
    {
        yield 'select' => [Query::select(['title', 'author.*']), ['authors'], 'authors'];
        yield 'select of an enabled collection' => [Query::select(['title', 'author.*']), [], null];
        yield 'select of its own attributes' => [Query::select(['*', 'author']), ['authors'], null];
        yield 'filter' => [Query::startsWith('author.phone', '+1'), ['authors'], 'authors'];
        yield 'filter inside a logical query' => [Query::or([Query::equal('title', ['a']), Query::and([Query::equal('author.name', ['b'])])]), ['authors'], 'authors'];
        yield 'order' => [Query::orderAsc('author.name'), ['authors'], 'authors'];
        yield 'group by' => [Query::groupBy(['author.name']), ['authors'], 'authors'];
        yield 'second hop' => [Query::select(['author.publisher.name']), ['publishers'], 'publishers'];
        yield 'enabled second hop behind a disabled first' => [Query::select(['author.publisher.name']), ['authors'], 'authors'];
        yield 'second hop not reached' => [Query::select(['author.*']), ['publishers'], null];
        yield 'value that looks like a path' => [Query::equal('title', ['author.name']), ['authors'], null];
        yield 'dotted path that is no relationship' => [Query::equal('meta.name', ['a']), ['authors'], null];
    }

    /**
     * @param  array<string, mixed>  $data
     * @param  list<string>  $disabled
     */
    #[DataProvider('data')]
    public function testDataThatChangesADisabledCollectionIsRefused(string $collection, array $data, array $disabled, ?string $refused): void
    {
        $this->assertRefusal($refused, fn (RelatedCollections $related) => $related->assertData($this->collection($collection), $data), $disabled);
    }

    /**
     * @return Iterator<string, array{string, array<string, mixed>, list<string>, ?string}>
     */
    public static function data(): Iterator
    {
        yield 'nested document' => ['posts', ['author' => ['name' => 'a']], ['authors'], 'authors'];
        yield 'nested document of an enabled collection' => ['posts', ['author' => ['name' => 'a']], [], null];
        yield 'second hop' => ['posts', ['author' => ['publisher' => ['name' => 'a']]], ['publishers'], 'publishers'];
        yield 'link stored on the document' => ['posts', ['author' => 'alice'], ['authors'], null];
        yield 'link stored on the related document' => ['authors', ['posts' => ['first']], ['posts'], 'posts'];
        yield 'cleared list of links stored on the related documents' => ['authors', ['posts' => []], ['posts'], 'posts'];
        yield 'cleared link stored on the related document' => ['authors', ['posts' => null], ['posts'], 'posts'];
        yield 'link stored on the related document, not sent' => ['authors', ['name' => 'a'], ['posts'], null];
        yield 'link stored in a junction' => ['posts', ['tags' => ['php']], ['tags'], null];
        yield 'nested document in a list' => ['posts', ['tags' => ['php', ['name' => 'new']]], ['tags'], 'tags'];
        yield 'nothing related' => ['posts', ['title' => 'a', 'author' => null, 'tags' => []], ['authors', 'tags'], null];
    }

    public function testANewDocumentHasNoLinkToClear(): void
    {
        $authors = $this->collection('authors');
        $this->assertRefusal(null, fn (RelatedCollections $related) => $related->assertData($authors, ['posts' => []], creates: true), ['posts']);
        $this->assertRefusal('posts', fn (RelatedCollections $related) => $related->assertData($authors, ['posts' => ['first']], creates: true), ['posts']);
    }

    public function testDocumentsOfADisabledCollectionAreLeftOut(): void
    {
        $post = fn (): Document => new Document([
            '$id' => 'first',
            'title' => 'First',
            'author' => new Document(['$id' => 'alice', 'name' => 'Alice', 'publisher' => new Document(['$id' => 'penguin', 'name' => 'Penguin'])]),
            'tags' => [new Document(['$id' => 'php', 'name' => 'PHP'])],
        ]);
        $strip = fn (array $disabled): array => $this->related($disabled)->strip($this->collection('posts'), $post())->getArrayCopy();

        $this->assertSame($post()->getArrayCopy(), $strip([]));

        $stripped = $strip(['authors', 'tags']);
        $this->assertSame('alice', $stripped['author'], 'a link the document stores is what a read without relationships returns');
        $this->assertSame([], $stripped['tags']);
        $this->assertSame('First', $stripped['title']);

        $nested = $strip(['publishers']);
        $this->assertSame('Alice', $nested['author']['name']);
        $this->assertSame('penguin', $nested['author']['publisher'], 'a disabled collection is left out at any depth');
    }

    /**
     * @param  callable(RelatedCollections): void  $request
     * @param  list<string>  $disabled
     */
    private function assertRefusal(?string $refused, callable $request, array $disabled): void
    {
        try {
            $request($this->related($disabled));
        } catch (Exception $refusal) {
            $this->assertNotNull($refused, 'the request must not be refused: ' . $refusal->getMessage());
            $this->assertSame(Exception::TABLE_NOT_FOUND, $refusal->getType());
            $this->assertStringContainsString("'{$refused}'", $refusal->getMessage(), 'the refusal names the disabled collection');

            return;
        }

        $this->assertNull($refused, 'the request must be refused');
    }

    /**
     * @param  list<string>  $disabled
     */
    private function related(array $disabled): RelatedCollections
    {
        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getAuthorization')->willReturn(new Authorization());
        $dbForProject->method('getDocument')->willReturnCallback(
            fn (string $registry, string $id): Document => $this->collection($id)->setAttribute('enabled', !\in_array($id, $disabled, true))
        );

        return new RelatedCollections($dbForProject, new Document(['$id' => 'main', '$sequence' => '1']), Exception::TABLE_NOT_FOUND);
    }

    private function collection(string $id): Document
    {
        $relationship = fn (string $key, string $related, string $type, string $side): Document => new Document([
            'key' => $key,
            'type' => 'relationship',
            'relatedCollection' => $related,
            'relationType' => $type,
            'twoWay' => true,
            'side' => $side,
        ]);

        return new Document(['$id' => $id, 'enabled' => true, 'attributes' => match ($id) {
            'posts' => [
                new Document(['key' => 'title', 'type' => 'string']),
                $relationship('author', 'authors', 'manyToOne', 'parent'),
                $relationship('tags', 'tags', 'manyToMany', 'parent'),
            ],
            'authors' => [
                $relationship('posts', 'posts', 'manyToOne', 'child'),
                $relationship('publisher', 'publishers', 'manyToOne', 'parent'),
            ],
            default => [],
        }]);
    }
}
