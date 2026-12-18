<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Factory;
use Appwrite\Database\Migration\Structure;
use Appwrite\Database\Migration\Verbatim;
use PDO;
use PDOException;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None as NoCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Event;
use Utopia\Database\Hook\Permissions;
use Utopia\Database\Hook\Tenancy;
use Utopia\Database\Index;
use Utopia\Database\Permission;
use Utopia\Database\Relationship;
use Utopia\Database\RelationshipSide;
use Utopia\Database\Role;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Pool;
use Utopia\Query\Schema\ColumnType;
use Utopia\Query\Schema\IndexType;

/**
 * Builds a legacy dedicated project's tables on the shared destination under the
 * names its scope translates them to, on real SQLite schemas for both sides.
 */
#[Group('relocation')]
final class StructureTest extends TestCase
{
    private const string SEQUENCE = '7';

    private const string POSTS = 'database_1_collection_1';

    private const string TAGS = 'database_1_collection_2';

    private const array NAMES = [
        self::POSTS => 'database_5_collection_3',
        self::TAGS => 'database_5_collection_4',
    ];

    private Fixture $fixture;

    private Database $source;

    private Verbatim $destination;

    private Structure $structure;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();
        $this->fixture->shared(system: false);

        $project = $this->fixture->project(self::SEQUENCE);
        $this->source = $this->fixture->legacy($project, system: false);
        $this->destination = $this->fixture->destination($project);
        $this->structure = new Structure();
    }

    public function testCreatesTheTableWithItsAttributesIndexesAndPermissions(): void
    {
        $permissions = [Permission::read(Role::any()), Permission::create(Role::users())];
        $this->posts($permissions, false);

        $this->assertTrue($this->create(self::POSTS));

        $collection = $this->definition($this->destination, self::NAMES[self::POSTS]);
        $this->assertSame(['title', 'views'], $this->keys($collection->getAttribute('attributes')));
        $this->assertSame(['title_index'], $this->keys($collection->getAttribute('indexes')));
        $this->assertSame($permissions, $collection->getPermissions());
        $this->assertFalse($collection->getAttribute('documentSecurity'));

        $this->fixture->create($this->destination, self::NAMES[self::POSTS], ['$id' => 'first', 'title' => 'Hello', 'views' => 3]);
        $this->assertSame('Hello', $this->fixture->read($this->destination, self::NAMES[self::POSTS], 'first')->getAttribute('title'));

        $this->assertFalse($this->create(self::POSTS), 'A table the destination already holds is left as it is');
        $this->assertSame([], $this->structure->discrepancies());
    }

    public function testTheTableIsOwnedByTheProjectsTenant(): void
    {
        $this->posts();

        $this->create(self::POSTS);

        $this->assertSame(self::SEQUENCE, (string) $this->definition($this->destination, self::NAMES[self::POSTS])->getTenant(), 'A table with no tenant is visible to, and dropped by, every other project');

        $other = $this->fixture->destination($this->fixture->project('8'));
        $this->assertNull($other->getAuthorization()->skip(static fn (): ?Collection => $other->findCollection(self::NAMES[self::POSTS])));
    }

    public function testAnIndexWithMoreLengthsThanAttributesIsBuiltFromItsAttributes(): void
    {
        $this->posts();
        $this->storeIndexes(self::POSTS, [$this->index('title_index', ['title'], [50, 50], ['ASC', 'ASC'])]);

        $this->assertTrue($this->create(self::POSTS));

        $built = $this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('indexes')[0];
        $this->assertSame(['title'], $built->getAttribute('attributes'));
        $this->assertSame([50], $built->getAttribute('lengths'));
    }

    /**
     * A shared pool's longest index is 767 characters, one short of a dedicated pool's,
     * and every bucket created before lengths were checked indexes its file names at 768.
     */
    public function testAnIndexLongerThanTheDestinationHoldsIsFitted(): void
    {
        $this->posts();
        $this->source->createAttribute(self::POSTS, Attribute::string('body', 2048));
        $this->storeIndexes(self::POSTS, [$this->index('body_index', ['body'], [768])]);

        $this->assertTrue($this->create(self::POSTS));

        $indexes = $this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('indexes');
        $this->assertSame(['body_index'], $this->keys($indexes));
        $this->assertSame([767], $indexes[0]->getAttribute('lengths'));
    }

    public function testAnIndexOverATextAttributeIsFittedByItsResolvedSize(): void
    {
        $this->posts();
        $this->source->createAttribute(self::POSTS, Attribute::text('notes'));
        $this->storeIndexes(self::POSTS, [$this->index('notes_index', ['notes'], [768])]);

        $this->assertTrue($this->create(self::POSTS));

        $this->assertSame([767], $this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('indexes')[0]->getAttribute('lengths'));
    }

    /**
     * A definition can outlive the column it indexed. The engine dropped that index
     * with the column, so there is nothing to carry over.
     */
    public function testAnIndexOverAnAttributeTheCollectionLacksIsLeftBehind(): void
    {
        $this->posts();
        $this->storeIndexes(self::POSTS, [
            $this->index('title_index', ['title']),
            $this->index('author_index', ['author_id']),
        ]);

        $this->assertTrue($this->create(self::POSTS));

        $this->assertSame(['title_index'], $this->keys($this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('indexes')));
        $this->assertSame([], $this->structure->discrepancies());
    }

    /**
     * On MySQL an index over an array attribute, keyed by tenant first, hides every
     * row whose array is empty from any query on the table.
     */
    public function testAnArrayIndexIsLeftOutOfAMySQLDestination(): void
    {
        $destination = $this->standalone(new SQLite(self::mysql()));
        $this->labelled();

        $this->assertTrue($this->structure->create($this->source, $destination, self::POSTS, self::NAMES[self::POSTS]));

        $this->assertSame(['title_index'], $this->keys($this->definition($destination, self::NAMES[self::POSTS])->getAttribute('indexes')));
        $this->assertSame(
            [self::NAMES[self::POSTS] . ': Index labels_index is not carried: it is over an array attribute, which MySQL cannot index per tenant'],
            $this->structure->discrepancies(),
        );
    }

    public function testAPooledDestinationIsAskedItsDriverWhileItHoldsTheConnection(): void
    {
        $destination = $this->standalone(self::pooled());
        $this->labelled();

        $this->assertTrue($this->structure->create($this->source, $destination, self::POSTS, self::NAMES[self::POSTS]));

        $this->assertSame(['title_index'], $this->keys($this->definition($destination, self::NAMES[self::POSTS])->getAttribute('indexes')));
        $this->assertSame(
            [self::NAMES[self::POSTS] . ': Index labels_index is not carried: it is over an array attribute, which MySQL cannot index per tenant'],
            $this->structure->discrepancies(),
        );
    }

    public function testAnArrayIndexIsKeptOnADestinationThatIsNotMySQL(): void
    {
        $this->labelled();

        $this->assertTrue($this->create(self::POSTS));

        $this->assertSame(['title_index', 'labels_index'], $this->keys($this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('indexes')));
        $this->assertSame([], $this->structure->discrepancies());
    }

    public function testATableTooWideToCreateAtOnceIsGrownAttributeByAttribute(): void
    {
        $destination = $this->standalone(self::refusing(indexes: ['views_index']));
        $this->posts();
        $this->source->createIndex(self::POSTS, Index::key('views_index', ['views']));

        $this->assertTrue($this->structure->create($this->source, $destination, self::POSTS, self::NAMES[self::POSTS]));

        $collection = $this->definition($destination, self::NAMES[self::POSTS]);
        $this->assertSame(['title', 'views'], $this->keys($collection->getAttribute('attributes')));
        $this->assertSame(['title_index'], $this->keys($collection->getAttribute('indexes')));
        $this->assertSame([Permission::read(Role::any()), Permission::create(Role::any())], $collection->getPermissions());
        $this->assertSame(self::SEQUENCE, (string) $collection->getTenant());

        $discrepancies = $this->structure->discrepancies();
        $this->assertCount(1, $discrepancies);
        $this->assertStringStartsWith(self::NAMES[self::POSTS] . ': Index views_index is not carried', $discrepancies[0]);
    }

    public function testAnAttributeThatStillDoesNotFitIsFatal(): void
    {
        $destination = $this->standalone(self::refusing(attributes: ['views']));
        $this->posts();

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Collection ' . self::POSTS . ' cannot hold attribute views on the destination as ' . self::NAMES[self::POSTS]);

        $this->structure->create($this->source, $destination, self::POSTS, self::NAMES[self::POSTS]);
    }

    public function testRelatesAManyToManyPairThroughAJunctionTheTenantOwns(): void
    {
        foreach (['filler_1', 'filler_2', 'filler_3'] as $filler) {
            $this->destination->createCollection(Collection::create(id: $filler));
        }
        $this->posts();
        $this->tags();
        $this->source->createRelationship(self::POSTS, Relationship::manyToMany(self::TAGS, 'tags', true, 'posts'));

        $this->create(self::POSTS);
        $this->create(self::TAGS);
        $this->assertSame(['title', 'views'], $this->keys($this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('attributes')), 'A table is created without its relationships');

        $this->relate(self::POSTS);
        $this->relate(self::TAGS);

        $posts = $this->definition($this->destination, self::NAMES[self::POSTS]);
        $tags = $this->definition($this->destination, self::NAMES[self::TAGS]);

        $relationship = $this->relationship($posts, 'tags');
        $this->assertSame(self::NAMES[self::TAGS], $relationship['relatedCollection']);
        $this->assertSame(RelationshipSide::Parent->value, $relationship['side']);
        $this->assertSame(RelationshipSide::Child->value, $this->relationship($tags, 'posts')['side']);
        $this->assertCount(1, $this->relationships($posts, 'tags'));
        $this->assertCount(1, $this->relationships($tags, 'posts'));

        $sourceJunction = '_' . $this->definition($this->source, self::POSTS)->getSequence() . '_' . $this->definition($this->source, self::TAGS)->getSequence();
        $destinationJunction = '_' . $posts->getSequence() . '_' . $tags->getSequence();
        $this->assertNotSame($sourceJunction, $destinationJunction);

        $junction = $this->destination->getAuthorization()->skip(fn (): ?Collection => $this->destination->findCollection($destinationJunction));
        $this->assertInstanceOf(Collection::class, $junction);
        $this->assertSame(self::SEQUENCE, (string) $junction->getTenant(), 'A junction with no tenant is visible to, and dropped by, every other project');
        $this->assertSame([], $this->structure->discrepancies());
    }

    public function testAPairRelatedFromItsChildFirstIsCreatedOnceFromItsParent(): void
    {
        $this->posts();
        $this->tags();
        $this->source->createRelationship(self::POSTS, Relationship::oneToMany(self::TAGS, 'tags', true, 'post'));
        $this->create(self::POSTS);
        $this->create(self::TAGS);

        $this->relate(self::TAGS);
        $this->relate(self::POSTS);

        $posts = $this->definition($this->destination, self::NAMES[self::POSTS]);
        $tags = $this->definition($this->destination, self::NAMES[self::TAGS]);

        $parent = $this->relationship($posts, 'tags');
        $this->assertSame(RelationshipSide::Parent->value, $parent['side']);
        $this->assertSame(self::NAMES[self::TAGS], $parent['relatedCollection']);

        $child = $this->relationship($tags, 'post');
        $this->assertSame(RelationshipSide::Child->value, $child['side']);
        $this->assertSame(self::NAMES[self::POSTS], $child['relatedCollection']);

        $this->assertCount(1, $this->relationships($posts, 'tags'));
        $this->assertCount(1, $this->relationships($tags, 'post'));
        $this->assertSame([], $this->structure->discrepancies());
    }

    public function testAnIndexOverARelationshipIsBuiltOnceItsRelationshipExists(): void
    {
        $this->posts();
        $this->tags();
        $this->source->createRelationship(self::POSTS, Relationship::manyToOne(self::TAGS, 'tag', false, 'posts'));
        $this->storeIndexes(self::POSTS, [
            ...$this->definition($this->source, self::POSTS)->getAttribute('indexes', []),
            $this->index('tag_title', ['tag', 'title']),
        ]);

        $this->create(self::POSTS);
        $this->create(self::TAGS);
        $this->assertSame(['title_index'], $this->keys($this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('indexes')));

        $this->relate(self::POSTS);
        $this->relate(self::TAGS);

        $this->assertSame(['title_index', '_index_tag', 'tag_title'], $this->keys($this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('indexes')));
        $this->assertSame([], $this->structure->discrepancies());
    }

    public function testAChildSideWhoseParentSideIsGoneIsNotCarried(): void
    {
        $this->posts();
        $this->tags();
        $this->source->createRelationship(self::POSTS, Relationship::oneToOne(self::TAGS, 'tag', false, 'post'));
        $this->forget(self::POSTS, 'tag');

        $this->create(self::POSTS);
        $this->create(self::TAGS);
        $this->relate(self::TAGS);
        $this->relate(self::POSTS);

        $this->assertSame(['label'], $this->keys($this->definition($this->destination, self::NAMES[self::TAGS])->getAttribute('attributes')));
        $this->assertSame(['title', 'views'], $this->keys($this->definition($this->destination, self::NAMES[self::POSTS])->getAttribute('attributes')));
        $this->assertSame(
            [self::NAMES[self::TAGS] . ': Relationship post is not carried: its other side is missing from ' . self::POSTS . ' on the source'],
            $this->structure->discrepancies(),
        );
    }

    public function testARelationshipWhoseRelatedCollectionHasNoDestinationIsNotCarried(): void
    {
        $this->posts();
        $this->tags();
        $this->source->createRelationship(self::POSTS, Relationship::manyToOne(self::TAGS, 'tag', false, 'posts'));
        $this->create(self::POSTS);

        $this->structure->relate($this->source, $this->destination, self::POSTS, new FakeScope([self::POSTS => self::NAMES[self::POSTS]], preserve: true));

        $posts = $this->definition($this->destination, self::NAMES[self::POSTS]);
        $this->assertSame(['title', 'views'], $this->keys($posts->getAttribute('attributes')));
        $this->assertSame(['title_index'], $this->keys($posts->getAttribute('indexes')));
        $this->assertSame([
            self::NAMES[self::POSTS] . ': Relationship tag is not carried: ' . self::TAGS . ' has no destination',
            self::NAMES[self::POSTS] . ': Index _index_tag is not carried: relationship tag is not carried',
        ], $this->structure->discrepancies());
    }

    private function create(string $sourceId): bool
    {
        return $this->structure->create($this->source, $this->destination, $sourceId, self::NAMES[$sourceId]);
    }

    private function relate(string $sourceId): void
    {
        $this->structure->relate($this->source, $this->destination, $sourceId, new FakeScope(self::NAMES, preserve: true));
    }

    /**
     * @param array<string>|null $permissions
     */
    private function posts(?array $permissions = null, bool $documentSecurity = true): void
    {
        $this->source->createCollection(Collection::create(
            id: self::POSTS,
            attributes: [
                Attribute::string('title', 128),
                Attribute::integer('views'),
            ],
            indexes: [Index::key('title_index', ['title'])],
            permissions: $permissions ?? [Permission::read(Role::any()), Permission::create(Role::any())],
            documentSecurity: $documentSecurity,
        ));
    }

    private function tags(): void
    {
        $this->source->createCollection(Collection::create(id: self::TAGS, attributes: [Attribute::string('label', 64)]));
    }

    private function labelled(): void
    {
        $this->posts();
        $this->source->createAttribute(self::POSTS, Attribute::string('labels', 64, array: true));
        $this->storeIndexes(self::POSTS, [
            $this->index('title_index', ['title']),
            $this->index('labels_index', ['labels']),
        ]);
    }

    /**
     * Drop a relationship side from the source definition, as a delete that did not
     * finish leaves it.
     */
    private function forget(string $collection, string $key): void
    {
        $attributes = \array_values(\array_filter(
            $this->definition($this->source, $collection)->getAttribute('attributes', []),
            static fn (Document $attribute): bool => $attribute->getId() !== $key,
        ));

        $this->source->getAuthorization()->skip(fn (): Document => $this->source->updateDocument(Database::METADATA, $collection, new Document(['attributes' => $attributes])));
    }

    /**
     * @param list<Document> $indexes
     */
    private function storeIndexes(string $collection, array $indexes): void
    {
        $this->source->getAuthorization()->skip(fn (): Document => $this->source->updateDocument(Database::METADATA, $collection, new Document(['indexes' => $indexes])));
    }

    /**
     * @param list<string> $attributes
     * @param list<int> $lengths
     * @param list<string> $orders
     */
    private function index(string $id, array $attributes, array $lengths = [], array $orders = []): Document
    {
        return new Document([
            '$id' => $id,
            'key' => $id,
            'type' => IndexType::Key->value,
            'attributes' => $attributes,
            'lengths' => $lengths,
            'orders' => $orders,
        ]);
    }

    private function definition(Database $database, string $collection): Collection
    {
        return $database->getAuthorization()->skip(static fn (): Collection => $database->getCollection($collection));
    }

    /**
     * @return array<string, mixed>
     */
    private function relationship(Document $collection, string $key): array
    {
        foreach ($this->relationships($collection, $key) as $attribute) {
            if ($attribute->getAttribute('type') === ColumnType::Relationship->value) {
                return $attribute->getAttribute('options');
            }
        }

        $this->fail("Relationship {$key} is missing on {$collection->getId()}");
    }

    /**
     * @return list<Document> the attributes of $collection defined under $key
     */
    private function relationships(Document $collection, string $key): array
    {
        return \array_values(\array_filter(
            $collection->getAttribute('attributes', []),
            static fn (Document $attribute): bool => $attribute->getId() === $key,
        ));
    }

    /**
     * @param array<Document> $documents
     * @return list<string>
     */
    private function keys(array $documents): array
    {
        return \array_values(\array_map(static fn (Document $document): string => $document->getId(), $documents));
    }

    /**
     * A destination on its own connection, configured as the move's tenant-scoped
     * destination handle is.
     */
    private function standalone(Adapter $adapter): Database
    {
        $database = new Database($adapter, new Cache(new NoCache()));

        $database
            ->setAuthorization($this->fixture->authorization)
            ->setValidation(false)
            ->setPreserveDates(true)
            ->setDropUnknownAttributes(true)
            ->setDatabase(APP_DATABASE)
            ->setSharedTables(true)
            ->setGlobalCollections(Factory::projectGlobalCollections())
            ->setTenant(self::SEQUENCE)
            ->setNamespace(Fixture::NAMESPACE);

        $database
            ->addHook(new Permissions())
            ->addHook(new Tenancy());

        $database->create();

        return $database;
    }

    /**
     * A connection that reports itself as MySQL's driver while running on SQLite.
     */
    private static function mysql(): PDO
    {
        return new class ('sqlite::memory:') extends PDO {
            #[\Override]
            public function getAttribute(int $attribute): mixed
            {
                return $attribute === PDO::ATTR_DRIVER_NAME ? 'mysql' : parent::getAttribute($attribute);
            }
        };
    }

    /**
     * A pool of one connection that reports MySQL's driver only while the pool has it lent
     * out, so a driver read after the connection went back reads SQLite's.
     */
    private static function pooled(): DatabasePool
    {
        $connection = new class ('sqlite::memory:') extends PDO {
            private ?Pool $pool = null;

            public function lend(Pool $pool): void
            {
                $this->pool = $pool;
            }

            #[\Override]
            public function getAttribute(int $attribute): mixed
            {
                $lent = $this->pool !== null && !$this->pool->isFull();

                return $attribute === PDO::ATTR_DRIVER_NAME && $lent ? 'mysql' : parent::getAttribute($attribute);
            }
        };

        $adapter = new SQLite($connection);
        $pool = new Pool(new Stack(), 'structure', 1, static fn (): SQLite => $adapter, 1.0);
        $connection->lend($pool);

        return new DatabasePool($pool);
    }

    /**
     * An engine that refuses a table of more than one column the way MySQL refuses a
     * row too large, and refuses the named attributes and indexes on their own.
     *
     * @param list<string> $attributes
     * @param list<string> $indexes
     */
    private static function refusing(array $attributes = [], array $indexes = []): SQLite
    {
        return new class (new PDO('sqlite::memory:'), $attributes, $indexes) extends SQLite {
            /**
             * @param list<string> $refusedAttributes
             * @param list<string> $refusedIndexes
             */
            public function __construct(
                object $pdo,
                private readonly array $refusedAttributes,
                private readonly array $refusedIndexes,
            ) {
                parent::__construct($pdo);
            }

            #[\Override]
            public function createCollection(string $collection, array $attributes = [], array $indexes = []): bool
            {
                if ($collection !== Database::METADATA && \count($attributes) > 1) {
                    throw self::refusal(1118, 'Row size too large');
                }

                return parent::createCollection($collection, $attributes, $indexes);
            }

            #[\Override]
            public function createAttribute(string $collection, Attribute $attribute): bool
            {
                if (\in_array($attribute->key, $this->refusedAttributes, true)) {
                    throw self::refusal(1118, 'Row size too large');
                }

                return parent::createAttribute($collection, $attribute);
            }

            #[\Override]
            public function createIndex(string $collection, Index $index, array $indexAttributeTypes = [], array $collation = [], Event $event = Event::IndexCreate): bool
            {
                if (\in_array($index->key, $this->refusedIndexes, true)) {
                    throw self::refusal(1069, 'Too many keys specified');
                }

                return parent::createIndex($collection, $index, $indexAttributeTypes, $collation, $event);
            }

            private static function refusal(int $code, string $message): PDOException
            {
                $error = new PDOException($message);
                $error->errorInfo = ['HY000', $code, $message];

                return $error;
            }
        };
    }
}
