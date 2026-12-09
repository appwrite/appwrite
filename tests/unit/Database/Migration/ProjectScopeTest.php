<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\CollectionKind;
use Appwrite\Database\Migration\ProjectScope;
use Appwrite\Database\Migration\Vanished;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Relationship;

/**
 * Two legacy projects whose rows all start at sequence 1 move onto one shared namespace
 * where another tenant already holds rows. Every sequence-derived name and id has to
 * land on a destination name of its own, resolved through the uid of the row that owns
 * the sequence.
 */
#[Group('relocation')]
final class ProjectScopeTest extends TestCase
{
    private const string DATABASES = 'databases';
    private const string BUCKETS = 'buckets';
    private const string ATTRIBUTES = 'attributes';
    private const string TOKENS = 'resourceTokens';
    private const string TRANSACTIONS = 'transactions';
    private const string TRANSACTION_LOGS = 'transactionLogs';
    private const string TOPICS = 'topics';
    private const string PUSH_LEDGER = 'pushLedger';

    private const string DATABASE = 'database_1';
    private const string POSTS = 'database_1_collection_1';
    private const string TAGS = 'database_1_collection_2';
    private const string BUCKET = 'bucket_1';

    private const string EXPIRES = '2030-01-01T00:00:00.000+00:00';

    private Fixture $fixture;

    private Document $seven;

    private Document $eight;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();
        $this->fixture->shared();

        $this->seven = $this->fixture->project('7');
        $this->eight = $this->fixture->project('8');

        $this->fixture->legacy($this->seven);
        $this->fixture->legacy($this->eight);

        $this->occupy($this->fixture->project('3'));
        $this->seed($this->seven, 'Seven');
        $this->seed($this->eight, 'Eight');
    }

    public function testSequenceNamesResolveThroughTheirParentUidToDistinctNamesPerTenant(): void
    {
        $seven = $this->scope($this->seven);
        $eight = $this->scope($this->eight);

        $sevenDatabase = $seven->translate(self::DATABASE);
        $eightDatabase = $eight->translate(self::DATABASE);

        $this->assertSame('database_' . $this->destinationSequence($this->seven, self::DATABASES, 'main'), $sevenDatabase);
        $this->assertSame('database_' . $this->destinationSequence($this->eight, self::DATABASES, 'main'), $eightDatabase);
        $this->assertNotSame($sevenDatabase, $eightDatabase);
        $this->assertNotSame(self::DATABASE, $sevenDatabase, 'Another tenant already holds destination sequence 1');

        $this->assertSame($sevenDatabase . '_collection_1', $seven->translate(self::POSTS), 'A table keeps its sequence inside the tenant-exclusive database');
        $this->assertSame($eightDatabase . '_collection_1', $eight->translate(self::POSTS));

        $sevenBucket = $seven->translate(self::BUCKET);

        $this->assertSame('bucket_' . $this->destinationSequence($this->seven, self::BUCKETS, 'bucket'), $sevenBucket);
        $this->assertNotSame($sevenBucket, $eight->translate(self::BUCKET));

        $this->assertSame(self::DATABASES, $seven->translate(self::DATABASES), 'A system collection is shared by every tenant under its own name');
    }

    public function testAMissingParentIsCopiedOnDemandAndAColumnTheDestinationLacksIsRecorded(): void
    {
        $source = $this->fixture->source($this->seven);
        $source->createAttribute(self::DATABASES, Attribute::string('retired', 64));
        $archive = $this->fixture->create($source, self::DATABASES, ['$id' => 'archive', 'name' => 'Archive', 'database' => Fixture::MAIN, 'retired' => 'yes']);

        $this->assertTrue($this->fixture->read($this->fixture->destination($this->seven), self::DATABASES, 'archive')->isEmpty());

        $scope = $this->scope($this->seven);
        $scope->translate('database_' . $archive->getSequence());

        $placed = $this->fixture->read($this->fixture->destination($this->seven), self::DATABASES, 'archive');

        $this->assertSame('Archive', $placed->getAttribute('name'));
        $this->assertSame('7', (string) $placed->getTenant());
        $this->assertSame(Fixture::MAIN, $placed->getAttribute('database'), 'The scope leaves the DSN for the relocation to rewrite once verified');
        $this->assertArrayNotHasKey('retired', $placed->getArrayCopy());
        $this->assertSame(
            ['databases.retired: a value was dropped from 1 translated row(s), e.g. archive, because the destination schema has no such attribute'],
            $scope->discrepancies(),
        );
    }

    public function testADeletedSourceParentVanishes(): void
    {
        $source = $this->fixture->source($this->seven);
        $source->getAuthorization()->skip(static fn (): bool => $source->deleteDocument(self::DATABASES, 'main'));
        $scope = $this->scope($this->seven);

        $this->assertTrue($this->vanishes(static fn (): string => $scope->translate(self::DATABASE)));
        $this->assertTrue($this->vanishes(static fn (): string => $scope->translate(self::POSTS)));
        $this->assertTrue($this->vanishes(static fn (): string => $scope->translateId(self::ATTRIBUTES, '1_1_title')));
        $this->assertTrue($this->fixture->read($this->fixture->destination($this->seven), self::DATABASES, 'main')->isEmpty());

        $bucket = $scope->translate(self::BUCKET);

        $this->assertSame('bucket_' . $this->destinationSequence($this->seven, self::BUCKETS, 'bucket'), $bucket);
    }

    public function testSchemaRowsCarryTheDestinationDatabaseSequence(): void
    {
        $scope = $this->scope($this->seven);
        $this->structure($this->seven, $scope);
        $database = $this->destinationSequence($this->seven, self::DATABASES, 'main');

        $attribute = $scope->translateDocument(self::ATTRIBUTES, $this->sourceRow($this->seven, self::ATTRIBUTES, '1_1_title'));
        $table = $scope->translateDocument(self::DATABASE, $this->sourceRow($this->seven, self::DATABASE, 'posts'));

        $this->assertSame($database . '_1_title', $scope->translateId(self::ATTRIBUTES, '1_1_title'));
        $this->assertSame($database . '_1_title', $attribute->getId());
        $this->assertSame($database, $attribute->getAttribute('databaseInternalId'));
        $this->assertSame('1', $attribute->getAttribute('collectionInternalId'), 'The table keeps its sequence inside the tenant-exclusive database');
        $this->assertSame($database, $table->getAttribute('databaseInternalId'));
        $this->assertSame('1_1_title', $this->sourceRow($this->seven, self::ATTRIBUTES, '1_1_title')->getId(), 'The source row is not mutated');
        $this->assertSame('users-1', $scope->translateId('users', 'users-1'));
        $this->assertSame([], $scope->skips());
    }

    public function testASchemaRowOfAnAttributeTheDestinationTableLacksIsSkippedAndRecorded(): void
    {
        $scope = $this->scope($this->seven);
        $this->structure($this->seven, $scope, title: false);

        $this->assertTrue($this->vanishes(static fn (): string => $scope->translateId(self::ATTRIBUTES, '1_1_title')));
        $this->assertTrue($this->vanishes(fn (): Document => $scope->translateDocument(self::ATTRIBUTES, $this->sourceRow($this->seven, self::ATTRIBUTES, '1_1_title'))));

        $scope->skipped(self::ATTRIBUTES, '1_1_title', 'a copy that caught the vanish records it again');

        $this->assertSame([self::ATTRIBUTES => ['1_1_title']], $scope->skips(), 'A row left behind is recorded once');
        $this->assertSame(
            ['attributes/1_1_title was not carried: the destination collection ' . $scope->translate(self::POSTS) . ' has no attribute title'],
            $scope->discrepancies(),
        );
    }

    public function testFileTokensFollowTheirBucketAndNameNoFileTheSourceLost(): void
    {
        $source = $this->fixture->source($this->seven);
        $this->fixture->create($source, self::BUCKETS, ['$id' => 'gone', 'name' => 'Gone']);
        $gone = $this->sourceRow($this->seven, self::BUCKETS, 'gone')->getSequence();
        $this->fixture->create($source, self::TOKENS, ['$id' => 'lost-file', 'resourceId' => 'bucket:lost', 'resourceInternalId' => '1:6', 'resourceType' => TOKENS_RESOURCE_TYPE_FILES]);
        $this->fixture->create($source, self::TOKENS, ['$id' => 'lost-bucket', 'resourceId' => 'gone:file', 'resourceInternalId' => $gone . ':1', 'resourceType' => TOKENS_RESOURCE_TYPE_FILES]);
        $source->getAuthorization()->skip(static fn (): bool => $source->deleteDocument(self::BUCKETS, 'gone'));

        $scope = $this->scope($this->seven);
        $scope->translate(self::BUCKET);
        $bucket = $this->destinationSequence($this->seven, self::BUCKETS, 'bucket');

        $this->assertSame($bucket . ':5', $this->token($scope, 'file-token'));
        $this->assertSame('1:5', $this->token($scope, 'site-token'), 'Only a file token names a bucket');
        $this->assertSame($bucket . ':' . ProjectScope::UNRESOLVED, $this->token($scope, 'lost-file'));
        $this->assertSame(ProjectScope::UNRESOLVED . ':' . ProjectScope::UNRESOLVED, $this->token($scope, 'lost-bucket'));
    }

    public function testSequencesArePreservedOnlyInTablesNamedForTheTenant(): void
    {
        $scope = $this->scope($this->seven);

        $this->assertTrue($scope->preservesSequence(self::DATABASE));
        $this->assertTrue($scope->preservesSequence(self::POSTS));
        $this->assertTrue($scope->preservesSequence(self::BUCKET));
        $this->assertTrue($scope->preservesSequence($this->sourceJunction($this->seven)));
        $this->assertFalse($scope->preservesSequence(self::DATABASES), 'A shared system table numbers its rows across every tenant');
        $this->assertFalse($scope->preservesSequence(self::ATTRIBUTES));
        $this->assertFalse($scope->preservesSequence('audit'));
    }

    public function testPairsCoverTheProjectExceptLegacyAndRetiredCollections(): void
    {
        $source = $this->fixture->source($this->seven);
        $source->createCollection(Collection::create(id: 'stats', attributes: [Attribute::string('metric', 64)]));
        $source->createCollection(Collection::create(id: 'leftover', attributes: [Attribute::string('value', 64)]));
        $source->getAuthorization()->skip(static fn (): bool => $source->deleteDocument(self::DATABASE, 'tags'));

        $scope = $this->scope($this->seven);
        $pairs = $this->pairs($scope->pairs([CollectionKind::System, CollectionKind::Database, CollectionKind::Collection, CollectionKind::Bucket]));
        $database = $this->destinationSequence($this->seven, self::DATABASES, 'main');

        foreach ([Database::METADATA, 'stats', 'leftover', self::TAGS, $this->sourceJunction($this->seven)] as $excluded) {
            $this->assertArrayNotHasKey($excluded, $pairs);
        }

        $this->assertSame(self::DATABASES, $pairs[self::DATABASES]);
        $this->assertSame('audit', $pairs['audit']);
        $this->assertSame('database_' . $database, $pairs[self::DATABASE]);
        $this->assertSame('database_' . $database . '_collection_1', $pairs[self::POSTS]);
        $this->assertSame('bucket_' . $this->destinationSequence($this->seven, self::BUCKETS, 'bucket'), $pairs[self::BUCKET]);
        $this->assertSame(\array_keys($this->pairs($scope->pairs())), \array_keys($pairs), 'Every kind is listed when none is asked for; the junction has no destination sides yet');
    }

    public function testATransactionLogFollowsItsTransactionToItsDestinationSequence(): void
    {
        $scope = $this->scope($this->seven);

        $log = $scope->translateDocument(self::TRANSACTION_LOGS, $this->sourceRow($this->seven, self::TRANSACTION_LOGS, 'log'));

        $this->assertSame($this->destinationSequence($this->seven, self::TRANSACTIONS, 'txn'), $log->getAttribute('transactionInternalId'));
        $this->assertNotSame('1', $log->getAttribute('transactionInternalId'), "Another tenant's transaction holds destination sequence 1");
        $this->assertSame($this->destinationSequence($this->seven, self::DATABASES, 'main'), $log->getAttribute('databaseInternalId'));
    }

    public function testALedgerRowFollowsItsTopicInstanceAndOneWhoseInstanceIsGoneIsUnbound(): void
    {
        $scope = $this->scope($this->seven);

        $bound = $scope->translateDocument(self::PUSH_LEDGER, $this->sourceRow($this->seven, self::PUSH_LEDGER, 'bound'));
        $orphaned = $scope->translateDocument(self::PUSH_LEDGER, $this->sourceRow($this->seven, self::PUSH_LEDGER, 'orphaned'));

        $this->assertSame($this->destinationSequence($this->seven, self::TOPICS, 'news'), $bound->getAttribute('topicInternalId'));
        $this->assertNotSame('1', $bound->getAttribute('topicInternalId'), "Another tenant's topic holds destination sequence 1");
        $this->assertNull($orphaned->getAttribute('topicInternalId'), 'A row of a deleted topic instance must not bind to the topic that reuses its id');
    }

    public function testARelationshipSideWithoutAColumnIsLeftOffTheRow(): void
    {
        $scope = $this->scope($this->seven);
        $this->structure($this->seven, $scope);

        $empty = $scope->translateDocument(self::POSTS, new Document(['$id' => 'post', 'title' => 'Post', 'tags' => null]));

        $this->assertSame(['$id' => 'post', 'title' => 'Post'], $empty->getArrayCopy());
        $this->assertSame([], $scope->discrepancies());

        $stale = $scope->translateDocument(self::POSTS, new Document(['$id' => 'stale', 'title' => 'Post', 'tags' => 'stale', 'ghost' => 'left behind']));

        $this->assertSame(['$id' => 'stale', 'title' => 'Post'], $stale->getArrayCopy(), 'A column the destination table has no attribute for is left off too');
        $this->assertSame([
            'database_1_collection_1.tags: a value was dropped from 1 translated row(s), e.g. stale, because the destination schema has no such attribute',
            'database_1_collection_1.ghost: a value was dropped from 1 translated row(s), e.g. stale, because the destination schema has no such attribute',
        ], $scope->discrepancies());
    }

    public function testAJunctionIsNamedFromTheDestinationMetadataOfItsSidesOnceTheyExist(): void
    {
        $scope = $this->scope($this->seven);
        $junction = $this->sourceJunction($this->seven);

        $this->assertSame([], $scope->pairs([CollectionKind::Junction]), 'A junction has no name before its sides exist on the destination');
        $this->assertCount(1, \array_filter($scope->discrepancies(), static fn (string $discrepancy): bool => \str_starts_with($discrepancy, $junction . ' was not carried')));

        $this->structure($this->seven, $scope);
        $destination = $this->fixture->destination($this->seven);
        $expected = '_' . $this->destinationCollection($this->seven, $scope->translate(self::POSTS))?->getSequence()
            . '_' . $this->destinationCollection($this->seven, $scope->translate(self::TAGS))?->getSequence();

        $this->assertSame([['source' => $junction, 'destination' => $expected]], $scope->pairs([CollectionKind::Junction]));
        $this->assertInstanceOf(Collection::class, $this->destinationCollection($this->seven, $expected), 'The name is the junction the destination relationship created');
        $this->assertNull($this->destinationCollection($this->eight, $expected), 'The junction belongs to its tenant alone');
        $this->assertSame([], $scope->discrepancies(), 'A junction named once its sides exist is no longer reported');
        $this->assertSame('7', (string) $destination->getAuthorization()->skip(static fn (): ?Collection => $destination->findCollection($expected))?->getTenant());
    }

    public function testAProductPoolScopeNamesItsTablesThroughTheMainResolver(): void
    {
        $this->fixture->shared(Fixture::VECTORS, system: false);
        $product = $this->fixture->legacy($this->seven, Fixture::VECTORS, system: false);
        $vectors = $this->fixture->create($this->fixture->source($this->seven), self::DATABASES, ['$id' => 'vectors', 'name' => 'Vectors', 'type' => 'vectorsdb', 'database' => Fixture::VECTORS]);
        $table = 'database_' . $vectors->getSequence() . '_collection_1';
        $product->createCollection(Collection::create(id: $table, attributes: [Attribute::string('label', 64)]));

        $main = $this->scope($this->seven);
        $scope = new ProjectScope($product, $this->fixture->destination($this->seven, Fixture::VECTORS), Fixture::system(), $main->resolver());

        $pairs = $scope->pairs();
        $database = $this->destinationSequence($this->seven, self::DATABASES, 'vectors');

        $this->assertSame($main->resolver(), $scope->resolver());
        $this->assertSame([['source' => $table, 'destination' => 'database_' . $database . '_collection_1']], $pairs);
        $this->assertSame(Fixture::VECTORS, $this->fixture->read($this->fixture->destination($this->seven), self::DATABASES, 'vectors')->getAttribute('database'));
        $this->assertTrue($scope->preservesSequence($table));
    }

    private function scope(Document $project): ProjectScope
    {
        return new ProjectScope($this->fixture->source($project), $this->fixture->destination($project), Fixture::system());
    }

    /**
     * Rows of another tenant that take the first sequences of the shared system tables.
     */
    private function occupy(Document $project): void
    {
        $destination = $this->fixture->destination($project);

        $this->fixture->create($destination, self::DATABASES, ['$id' => 'main', 'name' => 'Foreign']);
        $this->fixture->create($destination, self::BUCKETS, ['$id' => 'bucket', 'name' => 'Foreign']);
        $this->fixture->create($destination, self::TRANSACTIONS, ['$id' => 'txn', 'operations' => 0, 'expiresAt' => self::EXPIRES]);
        $this->fixture->create($destination, self::TOPICS, ['$id' => 'news', 'name' => 'Foreign news']);
    }

    private function seed(Document $project, string $name): void
    {
        $source = $this->fixture->source($project);

        $this->fixture->create($source, self::DATABASES, ['$id' => 'main', 'name' => $name, 'database' => Fixture::MAIN]);
        $source->createCollection(Collection::create(id: self::DATABASE, attributes: [
            Attribute::string('name', 128),
            Attribute::string('databaseInternalId', 64),
            Attribute::string('databaseId', 64),
        ]));
        $this->fixture->create($source, self::DATABASE, ['$id' => 'posts', 'name' => 'Posts', 'databaseInternalId' => '1', 'databaseId' => 'main']);
        $this->fixture->create($source, self::DATABASE, ['$id' => 'tags', 'name' => 'Tags', 'databaseInternalId' => '1', 'databaseId' => 'main']);
        $source->createCollection(Collection::create(id: self::POSTS, attributes: [Attribute::string('title', 128)]));
        $source->createCollection(Collection::create(id: self::TAGS, attributes: [Attribute::string('label', 128)]));
        $source->createRelationship(self::POSTS, Relationship::manyToMany(self::TAGS, 'tags', true, 'posts'));

        $this->fixture->create($source, self::BUCKETS, ['$id' => 'bucket', 'name' => $name]);
        $source->createCollection(Collection::create(id: self::BUCKET, attributes: [Attribute::string('name', 128)]));
        $this->fixture->create($source, self::BUCKET, ['$id' => 'file', '$sequence' => '5', 'name' => 'File']);

        $this->fixture->create($source, self::ATTRIBUTES, [
            '$id' => '1_1_title',
            'databaseInternalId' => '1',
            'databaseId' => 'main',
            'collectionInternalId' => '1',
            'collectionId' => 'posts',
            'key' => 'title',
            'status' => 'available',
        ]);
        $this->fixture->create($source, self::TOKENS, ['$id' => 'file-token', 'resourceId' => 'bucket:file', 'resourceInternalId' => '1:5', 'resourceType' => TOKENS_RESOURCE_TYPE_FILES]);
        $this->fixture->create($source, self::TOKENS, ['$id' => 'site-token', 'resourceId' => 'site:deployment', 'resourceInternalId' => '1:5', 'resourceType' => TOKENS_RESOURCE_TYPE_SITES]);
        $this->fixture->create($source, self::TRANSACTIONS, ['$id' => 'txn', 'operations' => 0, 'expiresAt' => self::EXPIRES]);
        $this->fixture->create($source, self::TRANSACTION_LOGS, [
            '$id' => 'log',
            'transactionInternalId' => '1',
            'databaseInternalId' => '1',
            'collectionInternalId' => '1',
            'action' => 'create',
            'data' => ['title' => 'Staged'],
        ]);
        $this->fixture->create($source, self::TOPICS, ['$id' => 'news', 'name' => 'News']);
        $this->fixture->create($source, self::PUSH_LEDGER, ['$id' => 'bound', 'topic' => 'news', 'topicInternalId' => '1', 'data' => ['body' => 'Bound'], 'sequence' => 1]);
        $this->fixture->create($source, self::PUSH_LEDGER, ['$id' => 'orphaned', 'topic' => 'news', 'topicInternalId' => '7', 'data' => ['body' => 'Orphaned'], 'sequence' => 2]);
    }

    /**
     * What {@see \Appwrite\Database\Migration\Structure} creates before a copy: the
     * project's two tables and the many-to-many relationship between them, through the
     * tenant's own handle.
     */
    private function structure(Document $project, ProjectScope $scope, bool $title = true): void
    {
        $destination = $this->fixture->destination($project);
        $posts = $scope->translate(self::POSTS);
        $tags = $scope->translate(self::TAGS);

        $destination->createCollection(Collection::create(id: $posts, attributes: $title ? [Attribute::string('title', 128)] : []));
        $destination->createCollection(Collection::create(id: $tags, attributes: [Attribute::string('label', 128)]));
        $destination->createRelationship($posts, Relationship::manyToMany($tags, 'tags', true, 'posts'));
    }

    private function token(ProjectScope $scope, string $documentId): string
    {
        return (string) $scope->translateDocument(self::TOKENS, $this->sourceRow($this->seven, self::TOKENS, $documentId))->getAttribute('resourceInternalId');
    }

    private function sourceJunction(Document $project): string
    {
        $source = $this->fixture->source($project);

        return $source->getAuthorization()->skip(static fn (): string => '_' . $source->getCollection(self::POSTS)->getSequence() . '_' . $source->getCollection(self::TAGS)->getSequence());
    }

    private function sourceRow(Document $project, string $collection, string $documentId): Document
    {
        return $this->fixture->read($this->fixture->source($project), $collection, $documentId);
    }

    private function destinationCollection(Document $project, string $collection): ?Collection
    {
        $destination = $this->fixture->destination($project);

        return $destination->getAuthorization()->skip(static fn (): ?Collection => $destination->findCollection($collection));
    }

    private function destinationSequence(Document $project, string $collection, string $documentId): string
    {
        $row = $this->fixture->read($this->fixture->destination($project), $collection, $documentId);

        $this->assertFalse($row->isEmpty(), "The destination tenant holds {$collection}/{$documentId}");

        return (string) $row->getSequence();
    }

    /**
     * @param list<array{source: string, destination: string}> $pairs
     * @return array<string, string>
     */
    private function pairs(array $pairs): array
    {
        return \array_column($pairs, 'destination', 'source');
    }

    private function vanishes(callable $translation): bool
    {
        try {
            $translation();
        } catch (Vanished) {
            return true;
        }

        return false;
    }
}
