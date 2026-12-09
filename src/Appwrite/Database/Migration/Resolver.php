<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Query;

/**
 * Maps source sequences onto destination sequences through the uid both sides share:
 * a dedicated source numbers each project's rows from 1 while a shared destination
 * assigns one sequence per table across every tenant. Both handles are scoped to the
 * project, so a uid lookup always matches on the tenant as well as the uid.
 */
final class Resolver
{
    /**
     * @var array<string, array<string, string>> collection => source sequence => destination sequence
     */
    private array $forward = [];

    /**
     * @var array<string, array<string, string>> collection => destination sequence => source sequence
     */
    private array $backward = [];

    /**
     * @var array<string, array<string, true>> collection => source sequence of a row found gone
     */
    private array $vanished = [];

    /**
     * @param \Closure(string, Document): Document $prepare rewrites a source row for the destination
     * @param bool $preserve whether a placed row keeps its source `$sequence`
     */
    public function __construct(
        private readonly Database $source,
        private readonly Verbatim $destination,
        private readonly \Closure $prepare,
        private readonly bool $preserve,
    ) {
    }

    /**
     * The destination sequence of the source row at $sequence, copying the row across
     * when the destination does not hold it yet.
     *
     * @throws Vanished when the source row is gone
     */
    public function destination(string $collection, string $sequence): string
    {
        if (isset($this->forward[$collection][$sequence])) {
            return $this->forward[$collection][$sequence];
        }

        if (isset($this->vanished[$collection][$sequence])) {
            throw new Vanished("{$collection} row {$sequence} no longer exists on the source");
        }

        $row = $this->find($this->source, $collection, $sequence);

        if ($row->isEmpty()) {
            $this->vanished[$collection][$sequence] = true;

            throw new Vanished("{$collection} row {$sequence} no longer exists on the source");
        }

        $resolved = (string) $this->place($collection, $row)->getSequence();
        $this->remember($collection, $sequence, $resolved);

        return $resolved;
    }

    /**
     * The source sequence of the destination row at $sequence.
     *
     * @throws Vanished when either side no longer holds the row
     */
    public function source(string $collection, string $sequence): string
    {
        if (isset($this->backward[$collection][$sequence])) {
            return $this->backward[$collection][$sequence];
        }

        $row = $this->find($this->destination, $collection, $sequence);

        if ($row->isEmpty()) {
            throw new Vanished("{$collection} row {$sequence} no longer exists on the destination");
        }

        $original = $this->read($this->source, $collection, $row->getId());

        if ($original->isEmpty()) {
            throw new Vanished("{$collection}/{$row->getId()} no longer exists on the source");
        }

        $resolved = (string) $original->getSequence();
        $this->remember($collection, $resolved, $sequence);

        return $resolved;
    }

    /**
     * Resolve the destination sequences of the source rows at $sequences in one read of
     * each side rather than one per row. A row either side lacks is left for
     * {@see destination()}, which places it or reports it vanished.
     *
     * @param array<string> $sequences
     */
    public function preload(string $collection, array $sequences): void
    {
        $wanted = \array_values(\array_unique(\array_filter(
            \array_map(\strval(...), $sequences),
            fn (string $sequence): bool => !isset($this->forward[$collection][$sequence]),
        )));

        if ($wanted === []) {
            return;
        }

        $sources = [];
        foreach ($this->rows($this->source, $collection, Document::SEQUENCE, $wanted) as $row) {
            $sources[$row->getId()] = (string) $row->getSequence();
        }

        $ids = \array_map(\strval(...), \array_keys($sources));

        foreach ($this->rows($this->destination, $collection, Document::ID, $ids) as $row) {
            $this->remember($collection, $sources[$row->getId()], (string) $row->getSequence());
        }
    }

    public function exists(Database $database, string $collection, string $sequence): bool
    {
        return !$this->find($database, $collection, $sequence)->isEmpty();
    }

    /**
     * Of $sequences, those $database holds a row of $collection at, in one read rather
     * than one per row; none when $database has no such collection.
     *
     * @param array<string> $sequences
     * @return list<string>
     */
    public function existing(Database $database, string $collection, array $sequences): array
    {
        $values = \array_values(\array_unique(\array_map(\strval(...), $sequences)));

        return \array_map(
            static fn (Document $row): string => (string) $row->getSequence(),
            $this->rows($database, $collection, Document::SEQUENCE, $values),
        );
    }

    public function read(Database $database, string $collection, string $documentId): Document
    {
        return $database->getAuthorization()->skip(
            fn (): Document => $database->getDocument($collection, $documentId),
        );
    }

    private function remember(string $collection, string $source, string $destination): void
    {
        $this->forward[$collection][$source] = $destination;
        $this->backward[$collection][$destination] = $source;
    }

    private function place(string $collection, Document $row): Document
    {
        $existing = $this->read($this->destination, $collection, $row->getId());

        if (!$existing->isEmpty()) {
            return $existing;
        }

        $stripped = [Document::TENANT, Document::COLLECTION];
        if (!$this->preserve) {
            $stripped[] = Document::SEQUENCE;
        }

        $copy = ($this->prepare)($collection, new Document($row->except($stripped)));

        try {
            $this->destination->verbatim(
                fn (): Document => $this->destination->ignoreDuplicates(
                    fn (): Document => $this->destination->getAuthorization()->skip(
                        fn (): Document => $this->destination->createDocument($collection, $copy),
                    ),
                ),
            );
        } catch (Duplicate) {
            // Whether the row that won is this uid's is decided by the read below.
        }

        $placed = $this->read($this->destination, $collection, $row->getId());

        if ($placed->isEmpty()) {
            throw new \RuntimeException("{$collection}/{$row->getId()} could not be copied: a different destination row holds a value its unique index requires");
        }

        return $placed;
    }

    /**
     * @param list<string> $values
     * @return list<Document>
     */
    private function rows(Database $database, string $collection, string $attribute, array $values): array
    {
        $rows = [];

        foreach (\array_chunk($values, \max(1, $database->getMaxQueryValues())) as $chunk) {
            try {
                $found = $database->getAuthorization()->skip(
                    fn (): array => $database->find($collection, [
                        Query::equal($attribute, $chunk),
                        Query::limit(\count($chunk)),
                    ]),
                );
            } catch (NotFound) {
                return [];
            }

            \array_push($rows, ...$found);
        }

        return $rows;
    }

    private function find(Database $database, string $collection, string $sequence): Document
    {
        try {
            $rows = $database->getAuthorization()->skip(
                fn (): array => $database->find($collection, [
                    Query::equal(Document::SEQUENCE, [$sequence]),
                    Query::limit(1),
                ]),
            );
        } catch (NotFound) {
            return new Document();
        }

        return $rows[0] ?? new Document();
    }
}
