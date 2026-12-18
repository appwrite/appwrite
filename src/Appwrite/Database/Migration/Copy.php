<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

final readonly class Copy
{
    private const string SUBQUERY = 'subQuery';

    private const int BUDGET = 8 * 1024 * 1024;

    public function __construct(
        private int $page = 1000,
        private int $budget = self::BUDGET,
    ) {
        if ($page < 1) {
            throw new \InvalidArgumentException('A page must hold at least one row');
        }
    }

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
     * Decoding a row an ignored-duplicates insert wrote would run subquery filters against a
     * `$sequence` the insert never read back. `skipFilters()` given no names turns every
     * filter, encryption included, off, so a collection without subqueries must not call it.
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
