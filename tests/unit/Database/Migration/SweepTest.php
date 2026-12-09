<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Sweep;
use Appwrite\Database\Migration\Verbatim;
use InvalidArgumentException;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Document;
use Utopia\Database\Query;

#[Group('relocation')]
final class SweepTest extends TestCase
{
    private const string SENTINEL = '999';

    private const string UPDATED = '2020-01-01T00:00:00.000+00:00';

    private const int MANY = 5;

    private const array SWEPT = ['functions', 'sessions', 'variables'];

    private const string SECRET = 'session-secret';

    private const array ENVIRONMENT = [
        '_APP_OPENSSL_KEY_CURRENT' => '1',
        '_APP_OPENSSL_KEY_V1' => 'sweep-test-key',
    ];

    /** @var array<string, string|false> */
    private array $environment = [];

    private Fixture $fixture;

    private Document $eight;

    private Verbatim $destination;

    protected function setUp(): void
    {
        foreach (self::ENVIRONMENT as $variable => $value) {
            $this->environment[$variable] = \getenv($variable);
            \putenv($variable . '=' . $value);
        }

        $this->fixture = new Fixture();
        $this->fixture->shared();

        $seven = $this->fixture->project('7');
        $this->eight = $this->fixture->project('8');

        $this->destination = $this->fixture->destination($seven);
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $variable => $value) {
            \putenv($value === false ? $variable : $variable . '=' . $value);
        }
    }

    public function testResolvesSimpleAndPolymorphicReferences(): void
    {
        $sequences = $this->seed($this->destination);

        $this->sweep()->run($this->destination, self::SWEPT);

        $this->assertSame($sequences['user'], $this->internalId('sessions', 'session', 'userInternalId'));
        $this->assertSame($sequences['function'], $this->internalId('variables', 'variable-function', 'resourceInternalId'));
        $this->assertSame($sequences['deployment'], $this->internalId('functions', 'fn', 'deploymentInternalId'));
    }

    public function testEachTenantResolvesSharedUidsToItsOwnRows(): void
    {
        $eight = $this->fixture->destination($this->eight);
        $theirs = $this->seed($eight);
        $ours = $this->seed($this->destination);

        $this->assertNotSame($ours['user'], $theirs['user'], 'the shared table must number the two tenants\' users apart');

        $this->sweep()->run($this->destination, self::SWEPT);

        $this->assertSame($ours['user'], $this->internalId('sessions', 'session', 'userInternalId'));
        $this->assertSame(self::SENTINEL, $this->internalId('sessions', 'session', 'userInternalId', $eight), 'sweeping one tenant must leave the other\'s rows alone');

        $this->sweep()->run($eight, self::SWEPT);

        $this->assertSame($theirs['user'], $this->internalId('sessions', 'session', 'userInternalId', $eight));
        $this->assertSame($theirs['function'], $this->internalId('variables', 'variable-function', 'resourceInternalId', $eight));
        $this->assertSame($ours['user'], $this->internalId('sessions', 'session', 'userInternalId'), 'the other tenant\'s sweep must not repoint ours');
        $this->assertSame($ours['function'], $this->internalId('variables', 'variable-function', 'resourceInternalId'));
    }

    public function testResolvesDatabaseAndBucketMetadataCollections(): void
    {
        $sequences = $this->seed($this->destination);
        $database = 'database_' . $sequences['database'];
        $bucket = 'bucket_' . $sequences['bucket'];

        $this->collection($database, ['databaseId', 'databaseInternalId']);
        $this->collection($bucket, ['bucketId', 'bucketInternalId']);
        $this->row($this->destination, $database, 'collection', ['databaseId' => 'db', 'databaseInternalId' => self::SENTINEL]);
        $this->row($this->destination, $bucket, 'file', ['bucketId' => 'bucket', 'bucketInternalId' => self::SENTINEL]);

        $this->sweep()->run($this->destination, [$database, $bucket]);

        $this->assertSame($sequences['database'], $this->internalId($database, 'collection', 'databaseInternalId'));
        $this->assertSame($sequences['bucket'], $this->internalId($bucket, 'file', 'bucketInternalId'));
    }

    public function testLeavesUserCollectionDataUntouched(): void
    {
        $sequences = $this->seed($this->destination);
        $collection = 'database_' . $sequences['database'] . '_collection_1';

        $this->collection($collection, ['userId', 'userInternalId']);
        $this->row($this->destination, $collection, 'row', ['userId' => 'john', 'userInternalId' => self::SENTINEL]);

        $this->assertSame(0, $this->sweep()->run($this->destination, [$collection]));
        $this->assertSame(
            self::SENTINEL,
            $this->internalId($collection, 'row', 'userInternalId'),
            'a user collection column named userInternalId is user data, never a reference to rewrite',
        );
    }

    public function testLeavesDanglingEmptyAndPlatformReferencesUntouched(): void
    {
        $this->seed($this->destination);

        $this->sweep()->run($this->destination, self::SWEPT);

        $this->assertSame(self::SENTINEL, $this->internalId('sessions', 'session-dangling', 'userInternalId'));
        $this->assertSame(self::SENTINEL, $this->internalId('sessions', 'session-empty', 'userInternalId'));
        $this->assertSame(self::SENTINEL, $this->internalId('variables', 'variable-project', 'resourceInternalId'));
        $this->assertSame(self::SENTINEL, $this->internalId('variables', 'variable-unknown', 'resourceInternalId'));
        $this->assertSame(self::SENTINEL, $this->internalId('functions', 'fn', 'scheduleInternalId'));
    }

    public function testARepeatRunWritesNoRow(): void
    {
        $sequences = $this->seed($this->destination);

        $this->assertSame(3, $this->sweep()->run($this->destination, self::SWEPT));
        $this->assertSame(0, $this->sweep()->run($this->destination, self::SWEPT), 'a resolved reference must not be rewritten');
        $this->assertSame($sequences['user'], $this->internalId('sessions', 'session', 'userInternalId'));
    }

    public function testOnlyRowsWhoseReferenceChangesAreWritten(): void
    {
        $this->seed($this->destination);
        $this->sweep()->run($this->destination, self::SWEPT);
        $this->row($this->destination, 'sessions', 'session-new', ['userId' => 'john', 'userInternalId' => self::SENTINEL]);

        $this->assertSame(1, $this->sweep()->run($this->destination, self::SWEPT));
    }

    public function testARewrittenRowKeepsItsDatesAndOtherAttributes(): void
    {
        $this->seed($this->destination);
        $before = $this->fixture->read($this->destination, 'sessions', 'session');

        $this->sweep()->run($this->destination, self::SWEPT);

        $after = $this->fixture->read($this->destination, 'sessions', 'session');
        $this->assertNotSame(self::SENTINEL, $after->getAttribute('userInternalId'));
        $this->assertSame($before->getUpdatedAt(), $after->getUpdatedAt());
        $this->assertSame($before->getCreatedAt(), $after->getCreatedAt());
        $this->assertSame('john', $after->getAttribute('userId'));
        $this->assertSame('Safari', $after->getAttribute('clientName'));
    }

    public function testARewrittenRowKeepsItsEncryptedSecretUnderExactlyOneLayerOfEncryption(): void
    {
        $sequences = $this->seed($this->destination);
        $this->row($this->destination, 'sessions', 'session-secret', ['userId' => 'john', 'userInternalId' => self::SENTINEL, 'secret' => self::SECRET]);
        $this->assertNotSame(self::SECRET, $this->ciphertext('session-secret'), 'The fixture must store the secret encrypted');

        $this->sweep()->run($this->destination, self::SWEPT);

        $this->assertSame($sequences['user'], $this->internalId('sessions', 'session-secret', 'userInternalId'), 'The sweep must rewrite the row that holds the secret');
        $this->assertNotSame(self::SECRET, $this->ciphertext('session-secret'), 'The rewritten row must still store its secret encrypted');
        $this->assertSame(self::SECRET, $this->fixture->read($this->destination, 'sessions', 'session-secret')->getAttribute('secret'), 'The rewritten secret must decrypt to its original value');
    }

    public function testACachedDocumentServesTheResolvedReference(): void
    {
        $sequences = $this->seed($this->destination);
        $this->assertSame(self::SENTINEL, $this->internalId('sessions', 'session', 'userInternalId'));

        $this->sweep()->run($this->destination, self::SWEPT);

        $this->assertSame($sequences['user'], $this->internalId('sessions', 'session', 'userInternalId'));
    }

    public function testPagesThroughMoreRowsThanOnePageHolds(): void
    {
        $sequences = $this->seed($this->destination);
        for ($index = 1; $index <= self::MANY; $index++) {
            $this->row($this->destination, 'sessions', "session-{$index}", ['userId' => 'john', 'userInternalId' => self::SENTINEL]);
        }

        (new Sweep(Fixture::system(), 2))->run($this->destination, ['sessions']);

        for ($index = 1; $index <= self::MANY; $index++) {
            $this->assertSame($sequences['user'], $this->internalId('sessions', "session-{$index}", 'userInternalId'));
        }
    }

    public function testSkipsACollectionTheDestinationDoesNotHold(): void
    {
        $this->assertSame(0, $this->sweep()->run($this->destination, ['database_424242', 'bucket_424242']));
    }

    public function testRejectsAPageThatWouldReadNothing(): void
    {
        $this->expectException(InvalidArgumentException::class);

        new Sweep(Fixture::system(), 0);
    }

    private function sweep(): Sweep
    {
        return new Sweep(Fixture::system());
    }

    /**
     * @return array{database: string, bucket: string, user: string, function: string, deployment: string}
     */
    private function seed(Verbatim $destination): array
    {
        $user = $this->row($destination, 'users', 'john');
        $database = $this->row($destination, 'databases', 'db');
        $bucket = $this->row($destination, 'buckets', 'bucket');
        $deployment = $this->row($destination, 'deployments', 'deployment');
        $function = $this->row($destination, 'functions', 'fn', [
            'deploymentId' => 'deployment',
            'deploymentInternalId' => self::SENTINEL,
            'scheduleId' => 'schedule',
            'scheduleInternalId' => self::SENTINEL,
        ]);

        $this->row($destination, 'sessions', 'session', ['userId' => 'john', 'userInternalId' => self::SENTINEL, 'clientName' => 'Safari']);
        $this->row($destination, 'sessions', 'session-dangling', ['userId' => 'ghost', 'userInternalId' => self::SENTINEL]);
        $this->row($destination, 'sessions', 'session-empty', ['userId' => '', 'userInternalId' => self::SENTINEL]);
        $this->row($destination, 'variables', 'variable-function', ['resourceId' => 'fn', 'resourceType' => 'function', 'resourceInternalId' => self::SENTINEL, 'key' => 'function']);
        $this->row($destination, 'variables', 'variable-project', ['resourceId' => 'fn', 'resourceType' => 'project', 'resourceInternalId' => self::SENTINEL, 'key' => 'project']);
        $this->row($destination, 'variables', 'variable-unknown', ['resourceId' => 'fn', 'resourceType' => 'functions', 'resourceInternalId' => self::SENTINEL, 'key' => 'unknown']);

        return [
            'database' => (string) $database->getSequence(),
            'bucket' => (string) $bucket->getSequence(),
            'user' => (string) $user->getSequence(),
            'function' => (string) $function->getSequence(),
            'deployment' => (string) $deployment->getSequence(),
        ];
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function row(Verbatim $destination, string $collection, string $documentId, array $attributes = []): Document
    {
        return $destination->withPreserveDates(true, fn (): Document => $destination->skipValidation(
            fn (): Document => $this->fixture->create($destination, $collection, [
                '$id' => $documentId,
                '$createdAt' => self::UPDATED,
                '$updatedAt' => self::UPDATED,
                ...$attributes,
            ]),
        ));
    }

    /**
     * @param list<string> $attributes
     */
    private function collection(string $collection, array $attributes): void
    {
        $this->destination->createCollection(Collection::create(
            id: $collection,
            attributes: \array_map(static fn (string $key): Attribute => Attribute::string(key: $key), $attributes),
        ));
    }

    private function ciphertext(string $documentId): mixed
    {
        $rows = $this->destination->skipFilters(fn (): array => $this->fixture->find($this->destination, 'sessions', [
            Query::equal(Document::ID, [$documentId]),
        ]));
        $this->assertCount(1, $rows);

        return $rows[0]->getAttribute('secret');
    }

    private function internalId(string $collection, string $documentId, string $attribute, ?Verbatim $destination = null): string
    {
        return (string) $this->fixture->read($destination ?? $this->destination, $collection, $documentId)->getAttribute($attribute);
    }
}
