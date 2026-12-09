<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Verbatim;
use Appwrite\Database\Migration\Verifier;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * A legacy project as a finished copy and sweep leave it on the shared tables, with a
 * second tenant holding rows of the same uids first so no destination sequence equals
 * its source one. A clean move verifies; a lost, surplus or wrongly-linked row does not.
 */
final class VerifierTest extends TestCase
{
    private const string TENANT = '7';

    private const string NEIGHBOUR = '8';

    private Fixture $fixture;

    private Database $source;

    private Verbatim $destination;

    /**
     * @var array<string, string> source collection => destination collection
     */
    private array $collections = [];

    /**
     * @var array<string, string> source uid => destination uid
     */
    private array $renamed = [];

    /**
     * @var list<string> source uids whose translation vanishes
     */
    private array $vanished = [];

    private string $definitions = '';

    private string $data = '';

    protected function setUp(): void
    {
        $this->fixture = new Fixture();
        $this->fixture->shared();

        $project = $this->fixture->project(self::TENANT);
        $neighbour = $this->fixture->project(self::NEIGHBOUR);

        $this->source = $this->fixture->legacy($project);
        $this->destination = $this->fixture->destination($project);
        $other = $this->fixture->destination($neighbour);

        foreach (['databases', 'users', 'functions'] as $collection) {
            $this->collections[$collection] = $collection;
        }
        $this->collections['sessions'] = 'sessions';
        $this->collections['variables'] = 'variables';

        $this->fixture->create($other, 'databases', ['$id' => 'db', 'name' => 'Neighbour']);
        $this->fixture->create($other, 'users', ['$id' => 'john']);
        $this->fixture->create($other, 'functions', ['$id' => 'fn', 'name' => 'Neighbour']);

        $sourceDatabase = $this->fixture->create($this->source, 'databases', ['$id' => 'db', 'name' => 'Main']);
        $sourceUser = $this->fixture->create($this->source, 'users', ['$id' => 'john']);
        $sourceFunction = $this->fixture->create($this->source, 'functions', ['$id' => 'fn', 'name' => 'Function']);

        $database = $this->fixture->create($this->destination, 'databases', ['$id' => 'db', 'name' => 'Main']);
        $user = $this->fixture->create($this->destination, 'users', ['$id' => 'john']);
        $function = $this->fixture->create($this->destination, 'functions', ['$id' => 'fn', 'name' => 'Function']);

        $this->fixture->create($this->source, 'sessions', ['$id' => 'session', 'userId' => 'john', 'userInternalId' => $sourceUser->getSequence()]);
        $this->fixture->create($this->source, 'variables', ['$id' => 'variable', 'key' => 'KEY', 'resourceType' => 'function', 'resourceId' => 'fn', 'resourceInternalId' => $sourceFunction->getSequence()]);
        $this->fixture->create($this->destination, 'sessions', ['$id' => 'session', 'userId' => 'john', 'userInternalId' => $user->getSequence()]);
        $this->fixture->create($this->destination, 'variables', ['$id' => 'variable', 'key' => 'KEY', 'resourceType' => 'function', 'resourceId' => 'fn', 'resourceInternalId' => $function->getSequence()]);

        $sourceDefinitions = 'database_' . $sourceDatabase->getSequence();
        $this->definitions = 'database_' . $database->getSequence();
        $this->collections[$sourceDefinitions] = $this->definitions;
        $this->table($this->source, $sourceDefinitions, ['databaseId', 'databaseInternalId', 'name']);
        $this->table($this->destination, $this->definitions, ['databaseId', 'databaseInternalId', 'name']);
        $sourceTable = $this->fixture->create($this->source, $sourceDefinitions, ['$id' => 'table', 'databaseId' => 'db', 'databaseInternalId' => $sourceDatabase->getSequence(), 'name' => 'Table']);
        $table = $this->fixture->create($this->destination, $this->definitions, ['$id' => 'table', 'databaseId' => 'db', 'databaseInternalId' => $database->getSequence(), 'name' => 'Table']);

        $sourceData = $sourceDefinitions . '_collection_' . $sourceTable->getSequence();
        $this->data = $this->definitions . '_collection_' . $table->getSequence();
        $this->collections[$sourceData] = $this->data;
        $this->table($this->source, $sourceData, ['userId', 'userInternalId']);
        $this->table($this->destination, $this->data, ['userId', 'userInternalId']);
        $this->fixture->create($this->source, $sourceData, ['$id' => 'row', 'userId' => 'john', 'userInternalId' => '42']);
        $this->fixture->create($this->destination, $this->data, ['$id' => 'row', 'userId' => 'john', 'userInternalId' => '42']);
    }

    public function testACleanMoveVerifies(): void
    {
        $this->assertSame([], $this->verify());
    }

    public function testDetectsAReferenceStillHoldingItsSourceSequence(): void
    {
        $this->update('sessions', 'session', ['userInternalId' => $this->fixture->read($this->source, 'users', 'john')->getSequence()]);

        $this->assertSame(['sessions.userInternalId: 1 row(s) point at the wrong users row'], $this->verify());
    }

    public function testDetectsAnEmptiedReference(): void
    {
        $this->update('sessions', 'session', ['userInternalId' => null]);

        $this->assertSame(['sessions.userInternalId: 1 row(s) point at the wrong users row'], $this->verify());
    }

    public function testDetectsAnInconsistentPolymorphicReference(): void
    {
        $this->update('variables', 'variable', ['resourceInternalId' => '123456']);

        $this->assertSame(['variables.resourceInternalId (function): 1 row(s) point at the wrong functions row'], $this->verify());
    }

    public function testDetectsAPolymorphicTypeNothingClassifies(): void
    {
        $this->update('variables', 'variable', ['resourceType' => 'mystery']);

        $this->assertSame(["variables.resourceInternalId: rows of type 'mystery' name no classified collection, so the sweep leaves their source sequences in place"], $this->verify());
    }

    public function testDetectsAnInconsistentReferenceOfADatabaseDefinition(): void
    {
        $this->update($this->definitions, 'table', ['databaseInternalId' => '123456']);

        $this->assertSame(["{$this->definitions}.databaseInternalId: 1 row(s) point at the wrong databases row"], $this->verify());
    }

    public function testAReferenceToAParentTheDestinationLacksIsNotJudged(): void
    {
        $this->update('sessions', 'session', ['userId' => 'nobody', 'userInternalId' => '123456']);

        $this->assertSame([], $this->verify());
    }

    public function testUserDataIsNotCheckedAsAReference(): void
    {
        $this->update($this->data, 'row', ['userInternalId' => '999']);

        $this->assertSame([], $this->verify(), 'A user collection userInternalId that names no user row is data, not a broken reference');
    }

    public function testReferencesAreOnlyCheckedWhenAsked(): void
    {
        $this->update('sessions', 'session', ['userInternalId' => '123456']);

        $this->assertSame([], $this->verify(references: false));
    }

    public function testDetectsAMissingDestinationRow(): void
    {
        $this->delete('sessions', 'session');

        $this->assertSame([
            'sessions: 1 source row(s) missing from the destination (session)',
            'sessions: count mismatch (source 1, carried 0, destination 0)',
        ], $this->verify());
    }

    public function testASkippedRowIsExcused(): void
    {
        $this->delete('sessions', 'session');

        $this->assertSame([], $this->verify(skipped: ['sessions' => ['session']]));
    }

    public function testASkippedRowTheDestinationHoldsAnywayIsNotASurplus(): void
    {
        $this->assertSame([], $this->verify(skipped: ['sessions' => ['session']]));
    }

    public function testDetectsASurplusDestinationRow(): void
    {
        $this->fixture->create($this->destination, 'users', ['$id' => 'ghost']);

        $this->assertSame(['users: count mismatch (source 1, carried 1, destination 2)'], $this->verify());
    }

    public function testRowsAreMatchedByTheirTranslatedUid(): void
    {
        $this->delete('sessions', 'session');
        $this->fixture->create($this->destination, 'sessions', ['$id' => 'renamed', 'userId' => 'john', 'userInternalId' => $this->fixture->read($this->destination, 'users', 'john')->getSequence()]);
        $this->renamed['session'] = 'renamed';

        $this->assertSame([], $this->verify());
    }

    public function testARowWhoseUidVanishesIsMissingUnlessSkipped(): void
    {
        $this->vanished = ['session'];

        $this->assertSame([
            'sessions: 1 source row(s) missing from the destination (session)',
            'sessions: count mismatch (source 1, carried 0, destination 1)',
        ], $this->verify());
    }

    public function testDetectsTwoSourceRowsTranslatingToOneDestinationRow(): void
    {
        $this->fixture->create($this->source, 'sessions', ['$id' => 'twin', 'userId' => 'john', 'userInternalId' => $this->fixture->read($this->source, 'users', 'john')->getSequence()]);
        $this->renamed['twin'] = 'session';

        $this->assertSame(['sessions: 1 source row(s) translate to a destination uid another source row already takes (twin)'], $this->verify());
    }

    public function testASkippedRowSharingADestinationUidIsNotACollision(): void
    {
        $this->fixture->create($this->source, 'sessions', ['$id' => 'twin', 'userId' => 'john', 'userInternalId' => $this->fixture->read($this->source, 'users', 'john')->getSequence()]);
        $this->renamed['twin'] = 'session';

        $this->assertSame([], $this->verify(skipped: ['sessions' => ['twin']]));
    }

    public function testACleanMoveSpanningSeveralPagesVerifies(): void
    {
        foreach (['second', 'third', 'fourth'] as $documentId) {
            $this->session($this->source, $documentId);
            $this->session($this->destination, $documentId);
        }

        $this->assertSame([], $this->verify(page: 2));
    }

    public function testRowsAndReferencesPastTheFirstPageAreChecked(): void
    {
        foreach (['second', 'third'] as $documentId) {
            $this->session($this->source, $documentId);
            $this->session($this->destination, $documentId);
        }
        $this->session($this->source, 'fourth');
        $this->update('sessions', 'third', ['userInternalId' => '123456']);

        $this->assertSame([
            'sessions: 1 source row(s) missing from the destination (fourth)',
            'sessions.userInternalId: 1 row(s) point at the wrong users row',
        ], $this->verify(page: 2));
    }

    public function testAPageMustHoldARow(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        new Verifier(Fixture::system(), 0);
    }

    public function testDetectsAMissingDestinationCollection(): void
    {
        $this->collections['sessions'] = 'database_999';

        $this->assertSame(['database_999: missing from the destination'], $this->verify());
    }

    /**
     * @param array<string, list<string>> $skipped source collection => uids the move left behind
     * @return list<string>
     */
    private function verify(bool $references = true, array $skipped = [], int $page = 1000): array
    {
        $scope = new FakeScope($this->collections, $this->renamed, $this->vanished);
        foreach ($skipped as $collection => $documentIds) {
            foreach ($documentIds as $documentId) {
                $scope->skipped($collection, $documentId, 'left behind by the test');
            }
        }

        $pairs = [];
        foreach ($this->collections as $source => $destination) {
            $pairs[] = ['source' => (string) $source, 'destination' => $destination];
        }

        return (new Verifier(Fixture::system(), $page))->verify($this->source, $this->destination, $pairs, $scope, $references);
    }

    /**
     * @param list<string> $attributes
     */
    private function table(Database $database, string $collection, array $attributes): void
    {
        $database->getAuthorization()->skip(static fn (): Collection => $database->createCollection(Collection::create(
            id: $collection,
            attributes: \array_map(static fn (string $key): Attribute => Attribute::string(key: $key, size: 128), $attributes),
        )));
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function update(string $collection, string $documentId, array $attributes): void
    {
        $this->destination->getAuthorization()->skip(fn (): Document => $this->destination->updateDocument($collection, $documentId, new Document($attributes)));
    }

    private function session(Database $database, string $documentId): void
    {
        $this->fixture->create($database, 'sessions', ['$id' => $documentId, 'userId' => 'john', 'userInternalId' => $this->fixture->read($database, 'users', 'john')->getSequence()]);
    }

    private function delete(string $collection, string $documentId): void
    {
        $this->destination->getAuthorization()->skip(fn (): bool => $this->destination->deleteDocument($collection, $documentId));
    }
}
