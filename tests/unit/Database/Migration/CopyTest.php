<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Copy;
use Appwrite\Database\Migration\Scope;
use Appwrite\Database\Migration\Vanished;
use Appwrite\Database\Migration\Verbatim;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;

final class CopyTest extends TestCase
{
    private const string ORDERS = 'orders';

    private const string SECRETS = 'secrets';

    private const string DEFAULT = 'typed';

    private const string KEY = 'copy-test-key';

    private const string KEY_VARIABLE = '_APP_OPENSSL_KEY_V1';

    private Fixture $fixture;

    private string|false $key = false;

    protected function setUp(): void
    {
        $this->key = \getenv(self::KEY_VARIABLE);
        \putenv(self::KEY_VARIABLE . '=' . self::KEY);

        $this->fixture = new Fixture();
    }

    protected function tearDown(): void
    {
        \putenv($this->key === false ? self::KEY_VARIABLE : self::KEY_VARIABLE . '=' . $this->key);
    }

    public function testEveryPageOfACollectionIsCopied(): void
    {
        [$source, $destination] = $this->orders();
        $this->rows($source, ['a', 'b', 'c', 'd', 'e']);

        $written = (new Copy(page: 2))->run($source, $destination, self::ORDERS, $this->scope());

        $this->assertSame(5, $written);
        $this->assertSame(['a', 'b', 'c', 'd', 'e'], $this->ids($destination, self::ORDERS));
    }

    public function testARunOverAPartlyCopiedCollectionFinishesItWithoutOverwritingWhatIsThere(): void
    {
        [$source, $destination] = $this->orders();
        $this->rows($source, ['a', 'b', 'c']);
        $this->fixture->create($destination, self::ORDERS, ['$id' => 'b', 'item' => 'already copied']);

        $copy = new Copy(page: 2);
        $this->assertSame(2, $copy->run($source, $destination, self::ORDERS, $this->scope()));
        $this->assertSame(0, $copy->run($source, $destination, self::ORDERS, $this->scope()), 'A second run finds everything copied');

        $ids = $this->ids($destination, self::ORDERS);
        \sort($ids);
        $this->assertSame(['a', 'b', 'c'], $ids);
        $this->assertSame('already copied', $this->fixture->read($destination, self::ORDERS, 'b')->getAttribute('item'));
        $this->assertSame('c', $this->fixture->read($destination, self::ORDERS, 'c')->getAttribute('item'));
    }

    public function testTheDestinationAssignsItsOwnSequenceByDefault(): void
    {
        [$source, $destination] = $this->orders();
        $this->fixture->create($source, self::ORDERS, ['$id' => 'a', '$sequence' => '41', 'item' => 'a']);

        (new Copy())->run($source, $destination, self::ORDERS, $this->scope());

        $this->assertNotSame('41', (string) $this->fixture->read($destination, self::ORDERS, 'a')->getSequence());
    }

    public function testASequenceTheScopePreservesIsKept(): void
    {
        [$source, $destination] = $this->orders();
        $this->fixture->create($source, self::ORDERS, ['$id' => 'a', '$sequence' => '41', 'item' => 'a']);
        $this->fixture->create($source, self::ORDERS, ['$id' => 'b', '$sequence' => '42', 'item' => 'b']);

        (new Copy())->run($source, $destination, self::ORDERS, $this->scope(preserve: true));

        $this->assertSame('41', (string) $this->fixture->read($destination, self::ORDERS, 'a')->getSequence());
        $this->assertSame('42', (string) $this->fixture->read($destination, self::ORDERS, 'b')->getSequence());

        $later = $this->fixture->create($destination, self::ORDERS, ['$id' => 'later', 'item' => 'later']);
        $this->assertGreaterThan(42, (int) $later->getSequence(), 'An insert after a preserving copy must not reuse a copied sequence');
    }

    public function testARowWhoseParentVanishedIsRecordedAndLeftBehind(): void
    {
        [$source, $destination] = $this->orders();
        $this->rows($source, ['a', 'orphan', 'c']);
        $scope = $this->scope(vanished: ['orphan']);

        $written = (new Copy())->run($source, $destination, self::ORDERS, $scope);

        $this->assertSame(2, $written);
        $this->assertSame(['a', 'c'], $this->ids($destination, self::ORDERS));
        $this->assertSame([self::ORDERS => ['orphan']], $scope->skips());
    }

    public function testTheScopeNamesTheDestinationCollectionAndIds(): void
    {
        [$source, $destination] = $this->orders();
        $destination->createCollection(Collection::create(
            id: 'renamed',
            attributes: [Attribute::string('item', 64)],
            permissions: [Permission::create(Role::any()), Permission::read(Role::any())],
        ));
        $this->rows($source, ['a', 'b']);

        (new Copy())->run($source, $destination, self::ORDERS, $this->scope(collections: [self::ORDERS => 'renamed'], ids: ['a' => 'translated']));

        $this->assertSame(['translated', 'b'], $this->ids($destination, 'renamed'));
        $this->assertSame([], $this->ids($destination, self::ORDERS));
    }

    public function testACollectionWhoseParentVanishedCopiesNothing(): void
    {
        [$source, $destination] = $this->orders();
        $this->rows($source, ['a']);

        $written = (new Copy())->run($source, $destination, self::ORDERS, $this->scope(collections: [self::ORDERS => null]));

        $this->assertSame(0, $written);
        $this->assertSame([], $this->ids($destination, self::ORDERS));
    }

    public function testACopyKeepsTheNullOfARowThatPredatesItsDefaultedColumn(): void
    {
        [$source, $destination] = $this->orders();
        $this->rows($source, ['old']);

        foreach ([$source, $destination] as $database) {
            $database->createAttribute(self::ORDERS, Attribute::string('note', 64, default: self::DEFAULT));
        }

        $this->rows($source, ['new']);
        $this->assertNull($this->fixture->read($source, self::ORDERS, 'old')->getAttribute('note'), 'The fixture must hold a row that predates its defaulted column');

        (new Copy())->run($source, $destination, self::ORDERS, $this->scope());

        $this->assertNull($this->fixture->read($destination, self::ORDERS, 'old')->getAttribute('note'), 'A row the source holds as null must not gain the default on the copy');
        $this->assertSame(self::DEFAULT, $this->fixture->read($destination, self::ORDERS, 'new')->getAttribute('note'));
    }

    public function testAnEncryptedValueIsCopiedUnderExactlyOneLayerOfEncryption(): void
    {
        [$source, $destination] = $this->pair();

        foreach ([$source, $destination] as $database) {
            $database->createCollection(Collection::create(
                id: self::SECRETS,
                attributes: [Attribute::string(key: 'value', size: 1024, filters: ['encrypt'])],
                permissions: [Permission::create(Role::any()), Permission::read(Role::any())],
            ));
        }

        $this->fixture->create($source, self::SECRETS, ['$id' => 'secret', 'value' => 'plain']);

        (new Copy())->run($source, $destination, self::SECRETS, $this->scope());

        $this->assertSame('plain', $this->fixture->read($destination, self::SECRETS, 'secret')->getAttribute('value'));

        $stored = $destination->skipFilters(fn (): array => $this->fixture->find($destination, self::SECRETS));
        $this->assertCount(1, $stored);
        $this->assertNotSame('plain', $stored[0]->getAttribute('value'), 'The destination must store the value encrypted');
    }

    public function testADeviceAndTheSessionsItHoldsAreCopied(): void
    {
        $this->fixture->shared();
        $project = $this->fixture->project('7');
        $source = $this->fixture->legacy($project);
        $destination = $this->fixture->destination($project);

        $device = $this->fixture->create($source, 'devices', [
            '$id' => 'device',
            '$permissions' => [Permission::read(Role::any())],
            'secret' => 'device-secret',
            'expire' => '2030-01-01 00:00:00.000',
        ]);
        $this->fixture->create($source, 'sessions', [
            '$id' => 'session',
            '$permissions' => [Permission::read(Role::any())],
            'userInternalId' => '1',
            'userId' => 'user',
            'deviceInternalId' => (string) $device->getSequence(),
            'deviceId' => 'device',
            'provider' => 'email',
            'expire' => '2030-01-01 00:00:00.000',
        ]);

        $copy = new Copy();
        $this->assertSame(1, $copy->run($source, $destination, 'devices', $this->scope()));
        $this->assertSame(1, $copy->run($source, $destination, 'sessions', $this->scope()));

        $copied = $this->fixture->read($destination, 'devices', 'device');
        $this->assertSame('device-secret', $copied->getAttribute('secret'), 'The encrypted secret must decrypt on the destination as it did on the source');
        $this->assertFalse($this->fixture->read($destination, 'sessions', 'session')->isEmpty());
    }

    public function testWithoutSubqueriesTurnsOffOnlyTheSubqueryFilters(): void
    {
        $this->fixture->shared();
        $project = $this->fixture->project('7');
        $source = $this->fixture->legacy($project);

        $this->fixture->create($source, 'devices', ['$id' => 'device', 'secret' => 'device-secret', 'expire' => '2030-01-01 00:00:00.000']);

        $filtered = $this->fixture->find($source, 'devices')[0];
        $this->assertIsArray($filtered->getAttribute('sessions'), 'Outside the callback the subquery fills the attribute');

        $unfiltered = Copy::withoutSubqueries($source, 'devices', fn (): Document => $this->fixture->find($source, 'devices')[0]);
        $this->assertNull($unfiltered->getAttribute('sessions'), 'Inside the callback the subquery must not run');
        $this->assertSame('device-secret', $unfiltered->getAttribute('secret'), 'Inside the callback decryption must still run');
    }

    public function testWithoutSubqueriesLeavesEveryFilterOnForACollectionWithoutOne(): void
    {
        [$source] = $this->pair();
        $source->createCollection(Collection::create(
            id: self::SECRETS,
            attributes: [Attribute::string(key: 'value', size: 1024, filters: ['encrypt'])],
            permissions: [Permission::create(Role::any()), Permission::read(Role::any())],
        ));

        Copy::withoutSubqueries($source, self::SECRETS, fn (): Document => $this->fixture->create($source, self::SECRETS, ['$id' => 'secret', 'value' => 'plain']));

        $stored = $source->skipFilters(fn (): array => $this->fixture->find($source, self::SECRETS));
        $this->assertNotSame('plain', $stored[0]->getAttribute('value'), 'A collection without subqueries must still encrypt');
        $this->assertSame('returned', Copy::withoutSubqueries($source, self::SECRETS, static fn (): string => 'returned'));
    }

    public function testSplitKeepsEachBatchWithinTheBudgetAndTheRowsInOrder(): void
    {
        $rows = \array_map(static fn (string $id): Document => new Document(['$id' => $id, 'value' => \str_repeat('x', 100)]), ['a', 'b', 'c', 'd', 'e']);
        $size = \strlen((string) \json_encode($rows[0]->getArrayCopy()));

        $batches = Copy::split($rows, $size * 2);

        $this->assertSame([['a', 'b'], ['c', 'd'], ['e']], \array_map(
            static fn (array $batch): array => \array_map(static fn (Document $row): string => $row->getId(), $batch),
            $batches,
        ));
    }

    public function testSplitSendsARowLargerThanTheBudgetAlone(): void
    {
        $small = new Document(['$id' => 'small']);
        $large = new Document(['$id' => 'large', 'value' => \str_repeat('x', 1000)]);

        $batches = Copy::split([$small, $large, $small], 100);

        $this->assertSame([[$small], [$large], [$small]], $batches);
        $this->assertSame([], Copy::split([], 100));
    }

    public function testAPageMustHoldARow(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        new Copy(page: 0);
    }

    /**
     * @return array{0: Database, 1: Verbatim}
     */
    private function pair(): array
    {
        $this->fixture->shared(system: false);
        $project = $this->fixture->project('7');

        return [$this->fixture->legacy($project, system: false), $this->fixture->destination($project)];
    }

    /**
     * @return array{0: Database, 1: Verbatim}
     */
    private function orders(): array
    {
        [$source, $destination] = $this->pair();

        foreach ([$source, $destination] as $database) {
            $database->createCollection(Collection::create(
                id: self::ORDERS,
                attributes: [Attribute::string('item', 64)],
                permissions: [Permission::create(Role::any()), Permission::read(Role::any())],
            ));
        }

        return [$source, $destination];
    }

    /**
     * @param list<string> $ids
     */
    private function rows(Database $database, array $ids): void
    {
        foreach ($ids as $id) {
            $this->fixture->create($database, self::ORDERS, ['$id' => $id, 'item' => $id]);
        }
    }

    /**
     * @return list<string>
     */
    private function ids(Database $database, string $collection): array
    {
        return \array_map(
            static fn (Document $row): string => $row->getId(),
            $this->fixture->find($database, $collection, [Query::orderAsc('$sequence')]),
        );
    }

    /**
     * @param list<string> $vanished uids whose parent the scope reports gone
     * @param array<string, ?string> $collections source collection => destination name, null when its parent is gone
     * @param array<string, string> $ids source uid => destination uid
     */
    private function scope(bool $preserve = false, array $vanished = [], array $collections = [], array $ids = []): Scope
    {
        return new class ($preserve, $vanished, $collections, $ids) implements Scope {
            /**
             * @var array<string, list<string>>
             */
            private array $skips = [];

            /**
             * @param list<string> $vanished
             * @param array<string, ?string> $collections
             * @param array<string, string> $ids
             */
            public function __construct(
                private readonly bool $preserve,
                private readonly array $vanished,
                private readonly array $collections,
                private readonly array $ids,
            ) {
            }

            public function translate(string $collection): string
            {
                if (!\array_key_exists($collection, $this->collections)) {
                    return $collection;
                }

                return $this->collections[$collection] ?? throw new Vanished("{$collection} lost its parent");
            }

            public function translateId(string $collection, string $documentId): string
            {
                return $this->ids[$documentId] ?? $documentId;
            }

            public function translateDocument(string $collection, Document $document): Document
            {
                if (\in_array($document->getId(), $this->vanished, true)) {
                    throw new Vanished("{$collection}/{$document->getId()} lost its parent");
                }

                return $document;
            }

            public function preservesSequence(string $collection): bool
            {
                return $this->preserve;
            }

            public function skipped(string $collection, string $documentId, string $reason): void
            {
                $this->skips[$collection][] = $documentId;
            }

            public function skips(): array
            {
                return $this->skips;
            }

            public function discrepancies(): array
            {
                return [];
            }
        };
    }
}
