<?php

namespace Appwrite\Database\Migration;

use InvalidArgumentException;
use Utopia\Console\Console;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

/**
 * Resolves every classified `*InternalId` of a tenant's destination rows from its stable
 * `*Id` uid sibling: the pointer becomes the `$sequence` of the row in the target
 * collection with the same tenant and `$id`. The destination handle is scoped to the
 * tenant, so neither the rows read nor the parents resolved can belong to another.
 *
 * Only system collections and the `database_{D}` / `bucket_{B}` metadata collections are
 * covered: a user collection's `userInternalId` is the user's data, not a reference. A
 * reference with no parent keeps its value, and a row already pointing at its parent is
 * not written, so a repeat run writes nothing.
 */
final readonly class Sweep
{
    public const int PAGE = 1000;

    private const string SUBQUERY = 'subQuery';

    /**
     * @param array<string> $system the project's system collection ids
     * @param int $page the most rows read per query
     */
    public function __construct(
        private array $system,
        private int $page = self::PAGE,
    ) {
        if ($page < 1) {
            throw new InvalidArgumentException("Sweep page must be at least 1, got {$page}");
        }
    }

    /**
     * @param array<string> $collections destination collection ids to sweep, in this
     *        order; one the destination does not hold is skipped
     * @return int rows rewritten
     */
    public function run(Database $destination, array $collections): int
    {
        $warned = [];
        $rewritten = 0;

        foreach ($collections as $collection) {
            $rewritten += $this->collection($destination, $collection, $warned);
        }

        return $rewritten;
    }

    /**
     * @param array<string, true> $warned
     */
    private function collection(Database $destination, string $collection, array &$warned): int
    {
        $definition = $this->definition($destination, $collection);
        if ($definition === null) {
            return 0;
        }

        $attributes = \array_map(static fn (Attribute $attribute): string => $attribute->key, $definition->attributes());

        foreach (Reference::unclassified($collection, $attributes, $this->system) as $attribute) {
            $this->warn($warned, "{$collection}.{$attribute}", "Sweep left {$collection}.{$attribute} untouched: no reference classification names it");
        }

        $rewritten = 0;

        foreach (Reference::derive($collection, $attributes, $this->system) as $reference) {
            $rewritten += $this->reference($destination, $definition, $reference, $warned);
        }

        if ($rewritten > 0) {
            $destination->purgeCachedCollection($collection);
        }

        return $rewritten;
    }

    /**
     * @param array<string, true> $warned
     */
    private function reference(Database $destination, Collection $definition, Reference $reference, array &$warned): int
    {
        $collection = $definition->getId();
        $subqueries = self::subqueries($definition);
        $columns = [Document::ID, Document::SEQUENCE, Document::UPDATED_AT, $reference->idColumn, $reference->internalIdColumn];
        if ($reference->typeColumn !== null) {
            $columns[] = $reference->typeColumn;
        }

        $rewritten = 0;
        $last = null;

        do {
            $queries = [
                Query::select($columns),
                Query::orderAsc(Document::SEQUENCE),
                Query::limit($this->page),
            ];
            if ($last !== null) {
                $queries[] = Query::cursorAfter($last);
            }

            $rows = $this->read($destination, $subqueries, static fn (): array => $destination->find($collection, $queries));
            $last = $rows === [] ? null : $rows[\array_key_last($rows)];

            $pointers = $this->pointers($collection, $reference, $rows, $warned);
            $sequences = $this->sequences($destination, $pointers);

            foreach ($pointers as [$row, $target, $uid]) {
                $sequence = $sequences[$target][$uid] ?? null;
                if ($sequence === null || $sequence === (string) $row->getAttribute($reference->internalIdColumn, '')) {
                    continue;
                }

                $this->write($destination, $subqueries, static fn (): Document => $destination->updateDocument(
                    $collection,
                    $row->getId(),
                    new Document([
                        $reference->internalIdColumn => $sequence,
                        Document::UPDATED_AT => $row->getUpdatedAt(),
                    ]),
                ));
                $rewritten++;
            }
        } while (\count($rows) === $this->page);

        return $rewritten;
    }

    /**
     * The rows of a page whose reference can resolve, with the collection and uid it names.
     * A row with no uid, or whose type names no row of this project, keeps its value.
     *
     * @param array<Document> $rows
     * @param array<string, true> $warned
     * @return list<array{0: Document, 1: string, 2: string}>
     */
    private function pointers(string $collection, Reference $reference, array $rows, array &$warned): array
    {
        $pointers = [];

        foreach ($rows as $row) {
            $uid = (string) $row->getAttribute($reference->idColumn, '');
            if ($uid === '') {
                continue;
            }

            $target = $reference->targetCollection;

            if ($reference->typeColumn !== null) {
                $type = (string) $row->getAttribute($reference->typeColumn, '');
                if ($type === '') {
                    continue;
                }

                if (!$reference->knows($type)) {
                    $this->warn($warned, "{$collection}.{$reference->internalIdColumn}:{$type}", "Sweep left {$collection}.{$reference->internalIdColumn} rows of type '{$type}' untouched: the type has no target");
                    continue;
                }

                $target = $reference->target($type);
            }

            if ($target !== null) {
                $pointers[] = [$row, $target, $uid];
            }
        }

        return $pointers;
    }

    /**
     * The sequences of the parents a page points at, one read per target and chunk. A
     * target the destination does not hold resolves nothing.
     *
     * @param list<array{0: Document, 1: string, 2: string}> $pointers
     * @return array<string, array<string, string>> target => uid => sequence
     */
    private function sequences(Database $destination, array $pointers): array
    {
        $uids = [];
        foreach ($pointers as [, $target, $uid]) {
            $uids[$target][$uid] = true;
        }

        $sequences = [];

        foreach ($uids as $target => $wanted) {
            $definition = $this->definition($destination, $target);
            if ($definition === null) {
                continue;
            }

            $subqueries = self::subqueries($definition);
            $chunks = \array_chunk(\array_map(\strval(...), \array_keys($wanted)), \max(1, $destination->getMaxQueryValues()));

            foreach ($chunks as $chunk) {
                $parents = $this->read($destination, $subqueries, static fn (): array => $destination->find($target, [
                    Query::equal(Document::ID, $chunk),
                    Query::select([Document::ID, Document::SEQUENCE]),
                    Query::limit(\count($chunk)),
                ]));

                foreach ($parents as $parent) {
                    $sequences[$target][$parent->getId()] = (string) $parent->getSequence();
                }
            }
        }

        return $sequences;
    }

    private function definition(Database $destination, string $collection): ?Collection
    {
        return $destination->getAuthorization()->skip(
            static fn (): ?Collection => $destination->findCollection($collection),
        );
    }

    /**
     * @template T
     * @param list<string> $subqueries
     * @param callable(): T $callback
     * @return T
     */
    private function read(Database $destination, array $subqueries, callable $callback): mixed
    {
        return $destination->getAuthorization()->skip(
            fn (): mixed => $this->withoutSubqueries($destination, $subqueries, $callback),
        );
    }

    /**
     * Writes as the copy did: dates kept, no defaults filled into the columns a row left
     * null, and no structure check on a row the destination already accepted.
     *
     * @template T
     * @param list<string> $subqueries
     * @param callable(): T $callback
     * @return T
     */
    private function write(Database $destination, array $subqueries, callable $callback): mixed
    {
        $verbatim = $destination instanceof Verbatim
            ? static fn (): mixed => $destination->verbatim($callback)
            : $callback;

        return $this->read(
            $destination,
            $subqueries,
            static fn (): mixed => $destination->withPreserveDates(
                true,
                static fn (): mixed => $destination->skipValidation($verbatim),
            ),
        );
    }

    /**
     * Runs $callback with the filters that fill a virtual attribute by querying another
     * collection turned off and every other filter, encryption among them, left on.
     * `skipFilters()` with an empty list would turn every filter off, so a collection
     * without one runs as it is.
     *
     * @template T
     * @param list<string> $subqueries
     * @param callable(): T $callback
     * @return T
     */
    private function withoutSubqueries(Database $destination, array $subqueries, callable $callback): mixed
    {
        return $subqueries === [] ? $callback() : $destination->skipFilters($callback, $subqueries);
    }

    /**
     * @return list<string>
     */
    private static function subqueries(Collection $definition): array
    {
        $filters = [];

        foreach ($definition->attributes() as $attribute) {
            foreach ($attribute->filters as $filter) {
                if (\str_starts_with($filter, self::SUBQUERY)) {
                    $filters[$filter] = true;
                }
            }
        }

        return \array_map(\strval(...), \array_keys($filters));
    }

    /**
     * @param array<string, true> $warned
     */
    private function warn(array &$warned, string $key, string $message): void
    {
        if (isset($warned[$key])) {
            return;
        }

        $warned[$key] = true;
        Console::warning($message);
    }
}
