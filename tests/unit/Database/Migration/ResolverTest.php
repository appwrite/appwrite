<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Resolver;
use Appwrite\Database\Migration\Vanished;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;
use Utopia\Database\Query;

/**
 * Two legacy projects number their rows from 1 and share uids; on the shared tables
 * each row has to resolve to its own tenant's copy through its uid.
 */
final class ResolverTest extends TestCase
{
    private const string DATABASES = 'databases';

    private const string CREATED = '2020-01-01T00:00:00.000+00:00';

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
    }

    public function testSequencesMapThroughTheUidToEachTenantsOwnRow(): void
    {
        $this->source($this->seven, ['$id' => 'main', 'name' => 'Seven']);
        $this->source($this->eight, ['$id' => 'main', 'name' => 'Eight']);

        $eight = $this->resolver($this->eight)->destination(self::DATABASES, '1');
        $resolver = $this->resolver($this->seven);
        $seven = $resolver->destination(self::DATABASES, '1');

        $this->assertNotSame($seven, $eight, 'Two tenants sharing a uid and a source sequence must resolve to distinct destination rows');
        $this->assertSame('Seven', $this->destinationRow($this->seven, 'main')->getAttribute('name'));
        $this->assertSame($seven, $this->destinationRow($this->seven, 'main')->getSequence());
        $this->assertSame('Eight', $this->destinationRow($this->eight, 'main')->getAttribute('name'));
        $this->assertSame($eight, $this->destinationRow($this->eight, 'main')->getSequence());

        $this->assertSame('1', $resolver->source(self::DATABASES, $seven));
        $this->assertSame($seven, $this->resolver($this->seven)->destination(self::DATABASES, '1'), 'A later resolver finds the placed row by its uid rather than copying it again');
        $this->assertCount(1, $this->fixture->find($this->fixture->destination($this->seven), self::DATABASES));
    }

    public function testAUidTheDestinationAlreadyHoldsIsNotCopiedAgain(): void
    {
        $this->source($this->seven, ['$id' => 'main', 'name' => 'Seven']);
        $held = $this->fixture->create($this->fixture->destination($this->seven), self::DATABASES, ['$id' => 'main', 'name' => 'Moved']);

        $this->assertSame($held->getSequence(), $this->resolver($this->seven)->destination(self::DATABASES, '1'));
        $this->assertSame('Moved', $this->destinationRow($this->seven, 'main')->getAttribute('name'));
    }

    public function testAMissingParentIsPlacedPreparedAndWithoutItsSourceSequence(): void
    {
        $this->source($this->seven, ['$id' => 'main', '$sequence' => '42', '$createdAt' => self::CREATED, 'name' => 'Seven']);

        $prepared = new Document();
        $resolver = $this->resolver($this->seven, prepare: static function (string $collection, Document $row) use (&$prepared): Document {
            $prepared = clone $row;

            return $row->setAttribute('description', 'prepared for ' . $collection);
        });

        $placed = $resolver->destination(self::DATABASES, '42');
        $row = $this->destinationRow($this->seven, 'main');

        $this->assertNotSame('42', $placed, 'A shared table assigns its own sequence');
        $this->assertSame($placed, $row->getSequence());
        $this->assertFalse($prepared->offsetExists(Document::SEQUENCE), 'The source sequence is stripped before the row is prepared');
        $this->assertFalse($prepared->offsetExists(Document::TENANT));
        $this->assertFalse($prepared->offsetExists(Document::COLLECTION));
        $this->assertSame('prepared for ' . self::DATABASES, $row->getAttribute('description'));
        $this->assertSame('7', (string) $row->getTenant());
        $this->assertSame(
            (new \DateTimeImmutable(self::CREATED))->getTimestamp(),
            (new \DateTimeImmutable((string) $row->getCreatedAt()))->getTimestamp(),
            'A placed row keeps its source dates',
        );
    }

    public function testAPreservingResolverKeepsTheSourceSequence(): void
    {
        $this->source($this->seven, ['$id' => 'main', '$sequence' => '42', 'name' => 'Seven']);

        $this->assertSame('42', $this->resolver($this->seven, preserve: true)->destination(self::DATABASES, '42'));
        $this->assertSame('42', $this->destinationRow($this->seven, 'main')->getSequence());
    }

    public function testASourceRowThatIsGoneVanishes(): void
    {
        $resolver = $this->resolver($this->seven);
        $vanished = 0;

        for ($attempt = 1; $attempt <= 2; $attempt++) {
            try {
                $resolver->destination(self::DATABASES, '99');
            } catch (Vanished) {
                $vanished++;
            }
        }

        $this->assertSame(2, $vanished, 'Every attempt must report the source row as vanished, the remembered one included');

        $this->assertSame([], $this->fixture->find($this->fixture->destination($this->seven), self::DATABASES), 'Nothing is placed for a vanished row');
    }

    public function testADestinationRowWithoutASourceVanishesBackwards(): void
    {
        $orphan = $this->fixture->create($this->fixture->destination($this->seven), self::DATABASES, ['$id' => 'orphan', 'name' => 'Orphan']);
        $resolver = $this->resolver($this->seven);

        $this->expectException(Vanished::class);

        $resolver->source(self::DATABASES, (string) $orphan->getSequence());
    }

    public function testADestinationSequenceNoRowHoldsVanishesBackwards(): void
    {
        $this->expectException(Vanished::class);

        $this->resolver($this->seven)->source(self::DATABASES, '99');
    }

    public function testPreloadResolvesTheRowsBothSidesHoldWithoutPlacingTheRest(): void
    {
        $this->source($this->seven, ['$id' => 'first', 'name' => 'First']);
        $this->source($this->seven, ['$id' => 'second', 'name' => 'Second']);
        $held = (string) $this->fixture->create($this->fixture->destination($this->seven), self::DATABASES, ['$id' => 'first', 'name' => 'First'])->getSequence();

        $resolver = $this->resolver($this->seven);
        $resolver->preload(self::DATABASES, ['1', '2']);

        $this->assertCount(1, $this->fixture->find($this->fixture->destination($this->seven), self::DATABASES), 'Preloading never places a row');

        $source = $this->fixture->source($this->seven);
        $source->getAuthorization()->skip(static fn (): bool => $source->deleteDocument(self::DATABASES, 'first'));

        $this->assertSame($held, $resolver->destination(self::DATABASES, '1'), 'A preloaded sequence resolves without reading the source again');
        $this->assertNotSame($held, $resolver->destination(self::DATABASES, '2'));
    }

    public function testExistingListsOnlyTheSequencesTheDatabaseHolds(): void
    {
        $this->source($this->seven, ['$id' => 'first', 'name' => 'First']);
        $source = $this->fixture->source($this->seven);
        $resolver = $this->resolver($this->seven);

        $this->assertSame(['1'], $resolver->existing($source, self::DATABASES, ['1', '1', '99']));
        $this->assertTrue($resolver->exists($source, self::DATABASES, '1'));
        $this->assertFalse($resolver->exists($source, self::DATABASES, '99'));
        $this->assertSame([], $resolver->existing($source, 'missing', ['1']), 'A collection the database lacks holds nothing');
        $this->assertFalse($resolver->exists($source, 'missing', '1'));
    }

    public function testReadScopesTheUidToTheTenant(): void
    {
        $this->fixture->create($this->fixture->destination($this->eight), self::DATABASES, ['$id' => 'main', 'name' => 'Eight']);
        $resolver = $this->resolver($this->seven);

        $this->assertTrue($resolver->read($this->fixture->destination($this->seven), self::DATABASES, 'main')->isEmpty());
        $this->assertSame('Eight', $resolver->read($this->fixture->destination($this->eight), self::DATABASES, 'main')->getAttribute('name'));
    }

    /**
     * @param (\Closure(string, Document): Document)|null $prepare
     */
    private function resolver(Document $project, bool $preserve = false, ?\Closure $prepare = null): Resolver
    {
        return new Resolver(
            $this->fixture->source($project),
            $this->fixture->destination($project),
            $prepare ?? static fn (string $collection, Document $row): Document => $row,
            $preserve,
        );
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function source(Document $project, array $attributes): Document
    {
        return $this->fixture->create($this->fixture->source($project), self::DATABASES, $attributes);
    }

    private function destinationRow(Document $project, string $documentId): Document
    {
        $rows = $this->fixture->find($this->fixture->destination($project), self::DATABASES, [Query::equal(Document::ID, [$documentId])]);

        $this->assertCount(1, $rows, "The destination tenant holds exactly one {$documentId}");

        return $rows[0];
    }
}
