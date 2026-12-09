<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

/**
 * Copies every row of one source collection into its destination, a page at a time.
 *
 * A row the destination already holds is left as it is, so a copy interrupted part way
 * is finished by running it again. Rows are written verbatim: a column the source holds
 * as null stays null rather than taking the column's default. `$sequence` is kept only
 * where the {@see Scope} says the destination preserves it; elsewhere the destination
 * assigns its own and the internal ids that point at it are corrected afterwards.
 */
final readonly class Copy
{
    private const string SUBQUERY = 'subQuery';

    private const int BUDGET = 8 * 1024 * 1024;

    /**
     * @param int $page rows read from the source at once
     * @param int $budget estimated bytes one destination insert may carry
     */
    public function __construct(
        private int $page = 1000,
        private int $budget = self::BUDGET,
    ) {
        if ($page < 1) {
            throw new \InvalidArgumentException('A page must hold at least one row');
        }
    }

    /**
     * @return int rows written, not counting those the destination already held
     */
    public function run(Database $source, Verbatim $destination, string $collection, Scope $scope): int
    {
        try {
            $target = $scope->translate($collection);
        } catch (Vanished) {
            return 0;
        }

        $preserve = $scope->preservesSequence($collection);
        $written = 0;
        $last = null;

        do {
            $rows = $this->read($source, $collection, $last);

            if ($rows === []) {
                break;
            }

            $last = $rows[\array_key_last($rows)];
            $written += $this->write($destination, $target, $this->prepare($collection, $rows, $scope, $preserve));
        } while (\count($rows) === $this->page);

        if ($preserve) {
            Counter::advance($destination, $target);
        }

        return $written;
    }

    /**
     * Runs $callback with the filters that fill an attribute by querying another
     * collection, such as a device's `sessions`, turned off and every other filter,
     * encryption among them, left on. Nothing stores those attributes, and decoding a
     * row an ignored-duplicates insert wrote would run them against a `$sequence` the
     * insert never read back. `skipFilters()` given no names turns every filter off, so a
     * collection without one runs $callback as it is.
     *
     * @template T
     * @param callable(): T $callback
     * @return T
     */
    public static function withoutSubqueries(Database $database, string $collection, callable $callback): mixed
    {
        $filters = [];

        foreach ($database->getCollection($collection)->attributes() as $attribute) {
            foreach ($attribute->filters as $filter) {
                if (\str_starts_with($filter, self::SUBQUERY)) {
                    $filters[] = $filter;
                }
            }
        }

        return $filters === [] ? $callback() : $database->skipFilters($callback, \array_values(\array_unique($filters)));
    }

    /**
     * Split rows, in order, into runs whose estimated size fits $budget. A row larger
     * than the budget on its own still goes, alone.
     *
     * @param array<Document> $rows
     * @return list<list<Document>>
     */
    public static function split(array $rows, int $budget): array
    {
        $batches = [];
        $batch = [];
        $bytes = 0;

        foreach ($rows as $row) {
            $size = self::size($row);

            if ($batch !== [] && $bytes + $size > $budget) {
                $batches[] = $batch;
                $batch = [];
                $bytes = 0;
            }

            $batch[] = $row;
            $bytes += $size;
        }

        if ($batch !== []) {
            $batches[] = $batch;
        }

        return $batches;
    }

    /**
     * @return list<Document>
     */
    private function read(Database $source, string $collection, ?Document $last): array
    {
        $queries = [Query::orderAsc(Document::SEQUENCE), Query::limit($this->page)];

        if ($last !== null) {
            $queries[] = Query::cursorAfter($last);
        }

        return \array_values($source->getAuthorization()->skip(
            fn (): array => self::withoutSubqueries(
                $source,
                $collection,
                fn (): array => $source->find($collection, $queries),
            ),
        ));
    }

    /**
     * @param list<Document> $rows
     * @return list<Document>
     */
    private function prepare(string $collection, array $rows, Scope $scope, bool $preserve): array
    {
        $stripped = $preserve
            ? [Document::TENANT, Document::COLLECTION]
            : [Document::SEQUENCE, Document::TENANT, Document::COLLECTION];

        $prepared = [];

        foreach ($rows as $row) {
            try {
                $documentId = $scope->translateId($collection, $row->getId());
                $translated = $scope->translateDocument($collection, $row);
            } catch (Vanished $error) {
                $scope->skipped($collection, $row->getId(), $error->getMessage());

                continue;
            }

            $prepared[] = (new Document($translated->except($stripped)))->setAttribute(Document::ID, $documentId);
        }

        return $prepared;
    }

    /**
     * @param list<Document> $rows
     */
    private function write(Verbatim $destination, string $target, array $rows): int
    {
        $written = 0;

        foreach (self::split($rows, $this->budget) as $batch) {
            $written += $destination->getAuthorization()->skip(
                fn (): int => $destination->ignoreDuplicates(
                    fn (): int => self::withoutSubqueries(
                        $destination,
                        $target,
                        fn (): int => $destination->verbatim(
                            fn (): int => $destination->createDocuments($target, $batch),
                        ),
                    ),
                ),
            );
        }

        return $written;
    }

    private static function size(Document $row): int
    {
        return \strlen((string) \json_encode(
            $row->getArrayCopy(),
            JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_PARTIAL_OUTPUT_ON_ERROR,
        ));
    }
}
