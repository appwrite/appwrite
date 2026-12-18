<?php

namespace Appwrite\Databases;

use Appwrite\Utopia\Database\Documents\User;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception;
use Utopia\Database\Exception\Timeout;
use Utopia\Database\ParsedQuery;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Query\CursorDirection;
use Utopia\Query\Method;
use Utopia\Query\OrderDirection;

/**
 * Service for managing transaction state and providing transaction-aware document operations
 *
 * This class provides methods to:
 * - Query documents with transaction awareness (getDocument, listDocuments, countDocuments)
 * - Apply bulk operations to transaction state for cross-operation visibility
 * - Replay transaction operations to build current state
 */
class TransactionState
{
    private const int DEFAULT_LIMIT = 25;

    private const string PENDING_TIMESTAMP = '9999-12-31T23:59:59.999+00:00';

    private Database $dbForProject;
    private Authorization $authorization;
    /**
     * @var callable(Document $database): Database
     */
    private mixed $getDatabasesDB;
    private User $user;
    /**
     * @var array<string, Database>
     */
    private array $databases = [];
    /**
     * @var array<string, array<Document>>
     */
    private array $logs = [];

    public function __construct(Database $dbForProject, Authorization $authorization, callable $getDatabasesDB, User $user)
    {
        $this->dbForProject = $dbForProject;
        $this->authorization = $authorization;
        $this->getDatabasesDB = $getDatabasesDB;
        $this->user = $user;
    }


    /**
     * Get a document with transaction-aware logic
     *
     * @param Document $database Target database document
     * @param string $collectionId Collection ID
     * @param string $documentId Document ID
     * @param string|null $transactionId Optional transaction ID
     * @param array $queries Optional query filters
     * @param array<Document> $pending Operations of the same request, staged before this read and not stored yet
     * @return Document
     * @throws Exception
     * @throws Exception\Query
     * @throws Timeout
     */
    public function getDocument(
        Document $database,
        string $collectionId,
        string $documentId,
        ?string $transactionId = null,
        array $queries = [],
        array $pending = []
    ): Document {
        $dbForDatabases = $this->dbForDatabases($database);
        if ($transactionId === null) {
            return $dbForDatabases->getDocument($collectionId, $documentId, $queries);
        }

        $state = $this->getTransactionState($transactionId, $pending);

        if (isset($state[$collectionId][$documentId])) {
            $docState = $state[$collectionId][$documentId];

            if (!$docState['exists']) {
                return new Document();
            }

            if ($docState['action'] === 'create') {
                return $this->applyProjection($docState['document'], $queries);
            }

            if ($docState['action'] === 'update' || $docState['action'] === 'upsert') {
                // Merge with committed version
                $committedDoc = $dbForDatabases->getDocument($collectionId, $documentId, $queries);
                if (!$committedDoc->isEmpty()) {
                    // Reapply projection in case transaction added new fields
                    return $this->applyProjection($this->merge($committedDoc, $docState), $queries);
                } elseif ($docState['action'] === 'upsert') {
                    return $this->applyProjection($this->increment($docState['document'], $docState), $queries);
                }
            }
        }
        return $dbForDatabases->getDocument($collectionId, $documentId, $queries);
    }

    /**
     * List documents with transaction-aware logic
     *
     * @param Document $database Target database document
     * @param string $collectionId Collection ID
     * @param string|null $transactionId Optional transaction ID
     * @param array $queries Optional query filters
     * @return array Array of Document objects
     * @throws Exception
     * @throws Exception\Query
     * @throws Timeout
     */
    public function listDocuments(
        Document $database,
        string $collectionId,
        ?string $transactionId = null,
        array $queries = []
    ): array {
        $dbForDatabases = $this->dbForDatabases($database);
        if ($transactionId === null) {
            return $dbForDatabases->find($collectionId, $queries);
        }

        $this->assertNotAggregated($queries);

        $staged = $this->getTransactionState($transactionId)[$collectionId] ?? [];
        if ($staged === []) {
            return $dbForDatabases->find($collectionId, $queries);
        }

        $parsed = Query::groupByType($queries);
        if ($parsed->joins === [] && !$parsed->distinct) {
            return $this->listPlainDocuments($dbForDatabases, $collectionId, $staged, $queries, $parsed);
        }
        if ($parsed->joins === [] && !$this->readsIds($parsed)) {
            return $this->listDistinctDocuments($dbForDatabases, $collectionId, $staged, $queries, $parsed);
        }

        $documents = [];
        $committed = [];

        foreach ($dbForDatabases->find($collectionId, $queries) as $row) {
            $id = $row->getId();
            $document = $this->overlay($row, $staged[$id] ?? null, !isset($committed[$id]), $queries);
            $committed[$id] = true;
            if ($document !== null) {
                $documents[] = $document;
            }
        }

        foreach ($staged as $id => $docState) {
            if (isset($committed[$id]) || !$docState['exists']) {
                continue;
            }
            if ($docState['action'] === 'create' || $docState['action'] === 'upsert') {
                $documents[] = $this->applyProjection($this->increment($docState['document'], $docState), $queries);
            }
        }

        return $documents;
    }

    /**
     * A join returns one row per joined row, all carrying the main document's $id: the staged state of
     * that $id applies to every one of them, and a staged create takes the place of the first.
     *
     * @param array<string, mixed>|null $docState
     * @param array<Query> $queries
     */
    private function overlay(Document $row, ?array $docState, bool $first, array $queries): ?Document
    {
        if ($docState === null) {
            return $row;
        }
        if (!$docState['exists']) {
            return null;
        }
        if ($docState['action'] === 'create') {
            return $first ? $this->applyProjection($docState['document'], $queries) : null;
        }
        if ($docState['action'] !== 'update' && $docState['action'] !== 'upsert') {
            return $row;
        }

        return $this->applyProjection($this->merge($row, $docState), $queries);
    }

    /**
     * A stored row as the staged writes leave it: their values laid over its own, then the increments staged
     * without a staged value to build on added to the value it holds.
     *
     * @param array<string, mixed> $docState
     */
    private function merge(Document $row, array $docState): Document
    {
        foreach ($docState['document']->getAttributes() as $key => $value) {
            if ($key !== '$id') {
                $row->setAttribute($key, $value);
            }
        }

        return $this->increment($row, $docState);
    }

    /**
     * @param array<string, mixed> $docState
     */
    private function increment(Document $document, array $docState): Document
    {
        foreach ($docState['increments'] ?? [] as $attribute => $delta) {
            $document->setAttribute($attribute, ($document->getAttribute($attribute) ?? 0) + $delta);
        }

        return $document;
    }

    /**
     * Count documents with transaction-aware logic
     *
     * @param Document $database Target database document
     * @param string $collectionId Collection ID
     * @param string|null $transactionId Optional transaction ID
     * @param array $queries Optional query filters
     * @return int Document count
     * @throws Exception
     * @throws Exception\Query
     * @throws Timeout
     */
    public function countDocuments(
        Document $database,
        string $collectionId,
        ?string $transactionId = null,
        array $queries = []
    ): int {
        $dbForDatabases = $this->dbForDatabases($database);
        if ($transactionId === null) {
            return $dbForDatabases->count($collectionId, $queries, APP_LIMIT_COUNT);
        }

        $this->assertNotAggregated($queries);

        $state = $this->getTransactionState($transactionId);
        $baseCount = $dbForDatabases->count($collectionId, $queries, APP_LIMIT_COUNT);

        if (!isset($state[$collectionId])) {
            return $baseCount;
        }

        $parsed = Query::groupByType($queries);
        if ($parsed->joins === [] && !$parsed->distinct) {
            $view = $this->resolveStaged($dbForDatabases, $collectionId, $state[$collectionId], $parsed->filters);

            return \max(0, $baseCount - \count($view->storedMatches) + \count(\array_filter($view->matches)));
        }
        if ($parsed->joins === [] && !$this->readsIds($parsed)) {
            [$removed, $added] = $this->stagedDistinct($dbForDatabases, $collectionId, $state[$collectionId], $queries, $parsed);

            return \max(0, $baseCount - \count($removed) + \count($added));
        }
        $committedRows = [];
        foreach ($dbForDatabases->find($collectionId, $queries) as $row) {
            $id = $row->getId();
            $committedRows[$id] = ($committedRows[$id] ?? 0) + 1;
        }

        $adjustedCount = $baseCount;

        $filters = $this->extractFilters($queries);

        foreach ($state[$collectionId] as $docId => $docState) {
            if (!$docState['exists']) {
                $adjustedCount -= $committedRows[$docId] ?? 0;
            } elseif ($docState['action'] === 'create') {
                // A create over a row the transaction deleted takes the place of its joined rows.
                $adjustedCount -= $committedRows[$docId] ?? 0;
                if ($this->documentMatchesFilters($docState['document'], $filters)) {
                    $adjustedCount++;
                }
            } elseif ($docState['action'] === 'update' || $docState['action'] === 'upsert') {
                $wasInResults = isset($committedRows[$docId]);
                $nowMatches = $this->documentMatchesFilters($docState['document'], $filters);

                if (!$wasInResults && $nowMatches && $docState['action'] === 'upsert') {
                    $adjustedCount++;
                } elseif ($wasInResults && !$nowMatches) {
                    $adjustedCount -= $committedRows[$docId];
                } elseif (!$wasInResults && $nowMatches) {
                    // Update shouldn't add a new doc, but upsert might have
                    if ($docState['action'] === 'upsert') {
                        $adjustedCount++;
                    }
                }
            }
        }

        return max(0, $adjustedCount);
    }

    /**
     * A read without joins or distinct over the stored rows and the staged writes together: the filters are applied to
     * staged creates and to the updated rows, then the order, cursor, offset and limit to the merged set. The stored
     * rows are read past the cursor in pages large enough that dropping every staged row still leaves the page full.
     *
     * @param array<string, array<string, mixed>> $staged
     * @param array<Query> $queries
     * @return array<Document>
     * @throws Exception\Query
     */
    private function listPlainDocuments(Database $dbForDatabases, string $collectionId, array $staged, array $queries, ParsedQuery $parsed): array
    {
        $view = $this->resolveStaged($dbForDatabases, $collectionId, $staged, $parsed->filters);
        $random = \in_array(OrderDirection::Random, $parsed->orderTypes, true);
        $orders = $this->orders($parsed);
        $limit = $parsed->limit ?? self::DEFAULT_LIMIT;
        $offset = $parsed->offset ?? 0;
        if ($offset + $limit > APP_LIMIT_COUNT) {
            throw new Exception\Query('Offset and limit together cannot exceed ' . APP_LIMIT_COUNT . " when reading a transaction's uncommitted changes. Use cursor pagination instead.");
        }
        $before = $parsed->cursorDirection === CursorDirection::Before;
        $cursor = $random ? null : $parsed->cursor;

        $window = \array_values(\array_filter(
            $queries,
            static fn (Query $query): bool => !\in_array($query->getMethod(), [Method::Limit, Method::Offset, Method::CursorAfter, Method::CursorBefore], true),
        ));
        $added = $this->selectOrderAttributes($parsed, $orders);
        if ($added !== []) {
            $window[] = Query::select($added);
        }

        $cursorKey = null;
        if ($cursor instanceof Document) {
            $cursorDocument = $view->documents[$cursor->getId()] ?? $cursor;
            $cursorPending = $view->pending[$cursor->getId()] ?? null;
            $cursorKey = $this->sortKey($cursorDocument, $orders, $cursorPending);
            $storedCursor = $this->storedCursor($collectionId, $cursor->getId(), $cursorDocument, $orders, $cursorPending);
            $window[] = $before ? Query::cursorBefore($storedCursor) : Query::cursorAfter($storedCursor);
        }
        $window[] = Query::limit($offset + $limit + \count($staged));

        $rows = [];
        foreach ($dbForDatabases->find($collectionId, $window) as $row) {
            if (!isset($staged[$row->getId()])) {
                $key = $this->sortKey($row, $orders, null);
                foreach ($added as $attribute) {
                    $row->removeAttribute($attribute);
                }
                $rows[] = ['document' => $row, 'key' => $key];
            }
        }

        foreach ($view->documents as $id => $document) {
            if (!$view->matches[$id]) {
                continue;
            }
            $key = $this->sortKey($document, $orders, $view->pending[$id] ?? null);
            if ($cursorKey !== null) {
                $comparison = $this->compareKeys($key, $cursorKey);
                if ($id === $cursor->getId() || ($before ? $comparison >= 0 : $comparison <= 0)) {
                    continue;
                }
            }
            $rows[] = ['document' => $this->applyProjection($document, $queries), 'key' => $key];
        }

        if (!$random) {
            \usort($rows, fn (array $a, array $b): int => $this->compareKeys($a['key'], $b['key']));
        }

        if ($before) {
            $rows = \array_reverse(\array_slice(\array_reverse($rows), $offset, $limit));
        } else {
            $rows = \array_slice($rows, $offset, $limit);
        }

        return \array_map(static fn (array $row): Document => $row['document'], $rows);
    }

    /**
     * A distinct read whose rows carry no ID, so a stored row cannot be matched to its staged writes: the distinct
     * rows of the stored documents, without the values only the staged documents held, and the values the staged
     * documents add, ordered and paged together.
     *
     * @param array<string, array<string, mixed>> $staged
     * @param array<Query> $queries
     * @return array<Document>
     * @throws Exception\Query
     */
    private function listDistinctDocuments(Database $dbForDatabases, string $collectionId, array $staged, array $queries, ParsedQuery $parsed): array
    {
        $limit = $parsed->limit ?? self::DEFAULT_LIMIT;
        $offset = $parsed->offset ?? 0;
        if ($offset + $limit > APP_LIMIT_COUNT) {
            throw new Exception\Query('Offset and limit together cannot exceed ' . APP_LIMIT_COUNT . " when reading a transaction's uncommitted changes.");
        }
        if ($parsed->cursor !== null) {
            throw new Exception\Query("Cursor pagination is not supported for a distinct read of a transaction's uncommitted changes. Use offset pagination instead.");
        }

        $selected = $this->selected($parsed);
        $orders = [];
        foreach ($parsed->orderAttributes as $position => $attribute) {
            if ($attribute === '' || $parsed->orderTypes[$position] === OrderDirection::Random) {
                continue;
            }
            // A distinct row holds only the selected values, so there is nothing else to order it by.
            if (!\in_array($attribute, $selected, true)) {
                throw new Exception\Query("A distinct read of a transaction's uncommitted changes can only be ordered by a selected attribute.");
            }
            $orders[] = [$attribute, $parsed->orderTypes[$position]];
        }

        [$removed, $added] = $this->stagedDistinct($dbForDatabases, $collectionId, $staged, $queries, $parsed);

        $window = \array_values(\array_filter(
            $queries,
            static fn (Query $query): bool => !\in_array($query->getMethod(), [Method::Limit, Method::Offset], true),
        ));
        $window[] = Query::limit($offset + $limit + \count($removed));

        $rows = [];
        foreach ($dbForDatabases->find($collectionId, $window) as $row) {
            if (!isset($removed[$this->valuesKey($row, $selected)])) {
                $rows[] = $row;
            }
        }
        \array_push($rows, ...\array_values($added));

        if ($orders !== []) {
            $keys = \array_map(fn (Document $row): array => $this->sortKey($row, $orders, null), $rows);
            \uksort($rows, fn (int $a, int $b): int => $this->compareKeys($keys[$a], $keys[$b]) ?: $a <=> $b);
        }

        return \array_slice(\array_values($rows), $offset, $limit);
    }

    /**
     * How the staged documents change a distinct read without IDs, as two sets keyed by the selected values: the
     * values only staged documents held as stored and no longer hold, and the values they hold that no stored document
     * does. One grouped count tells how many stored documents hold each value.
     *
     * @param array<string, array<string, mixed>> $staged
     * @param array<Query> $queries
     * @return array{array<string, true>, array<string, Document>}
     * @throws Exception\Query
     */
    private function stagedDistinct(Database $dbForDatabases, string $collectionId, array $staged, array $queries, ParsedQuery $parsed): array
    {
        $selected = $this->selected($parsed);
        $ids = \array_map(\strval(...), \array_keys($staged));
        $view = $this->resolveStaged($dbForDatabases, $collectionId, $staged, $parsed->filters);

        $chunk = \max(1, $dbForDatabases->getMaxQueryValues());

        $candidates = $previous = $current = [];
        foreach (\array_chunk($ids, $chunk) as $batch) {
            foreach ($dbForDatabases->find($collectionId, [...$parsed->filters, Query::equal('$id', $batch), Query::select($selected), Query::limit(\count($batch))]) as $row) {
                $key = $this->valuesKey($row, $selected);
                $previous[$key] = ($previous[$key] ?? 0) + 1;
                $candidates[$key] = $row;
            }
        }
        foreach ($view->documents as $id => $document) {
            if ($view->matches[$id]) {
                $row = $this->applyProjection($document, $queries);
                $key = $this->valuesKey($row, $selected);
                $current[$key] ??= $row;
                $candidates[$key] ??= $row;
            }
        }
        if ($candidates === []) {
            return [[], []];
        }

        // A group a batch's conditions reach holds every stored row with its values, so batches agree on its count.
        $held = [];
        foreach (\array_chunk($candidates, $chunk) as $batch) {
            $conditions = [];
            foreach ($selected as $attribute) {
                $values = [];
                $null = false;
                foreach ($batch as $row) {
                    $value = $row->getAttribute($attribute);
                    if (\is_array($value)) {
                        throw new Exception\Query("A distinct read of an array attribute is not supported over a transaction's uncommitted changes.");
                    }
                    if ($value === null) {
                        $null = true;
                    } else {
                        $values[] = $value;
                    }
                }
                $options = $values === [] ? [] : [Query::equal($attribute, \array_values(\array_unique($values, SORT_REGULAR)))];
                if ($null) {
                    $options[] = Query::isNull($attribute);
                }
                $conditions[] = \count($options) === 1 ? $options[0] : Query::or($options);
            }

            foreach ($dbForDatabases->aggregate($collectionId, [...$parsed->filters, ...$conditions, Query::count('*', 'held'), Query::groupBy($selected), Query::limit(PHP_INT_MAX)]) as $group) {
                $held[$this->valuesKey(new Document($group), $selected)] = (int) $group['held'];
            }
        }

        $removed = $added = [];
        foreach ($previous as $key => $count) {
            if (!isset($current[$key]) && ($held[$key] ?? 0) <= $count) {
                $removed[$key] = true;
            }
        }
        foreach ($current as $key => $row) {
            if (($held[$key] ?? 0) === 0) {
                $added[$key] = $row;
            }
        }

        return [$removed, $added];
    }

    /**
     * Whether a read returns each row's ID: one selecting `$id`, every attribute, or nothing in particular.
     */
    private function readsIds(ParsedQuery $parsed): bool
    {
        $selected = $this->selected($parsed);

        return $selected === [] || \array_intersect(['$id', '*'], $selected) !== [];
    }

    /**
     * The attributes a read selects, in order.
     *
     * @return list<string>
     */
    private function selected(ParsedQuery $parsed): array
    {
        $selected = [];
        foreach ($parsed->selections as $selection) {
            \array_push($selected, ...$selection->getValues());
        }

        return $selected;
    }

    /**
     * A row's values of $attributes as one key, numbers compared by value whatever their type.
     *
     * @param list<string> $attributes
     */
    private function valuesKey(Document $row, array $attributes): string
    {
        return \serialize(\array_map(static function (string $attribute) use ($row): mixed {
            $value = $row->getAttribute($attribute);

            return \is_int($value) ? (float) $value : $value;
        }, $attributes));
    }

    /**
     * The staged documents of one collection as a plain read sees them: a staged update laid over the stored row the
     * caller can read, a staged create or upsert of a new row as staged. Whether each matches the filters is decided by
     * the database for a stored row whose staged changes leave the filtered attributes alone, and by
     * documentMatchesFilters() otherwise.
     *
     * @param array<string, array<string, mixed>> $staged
     * @param array<Query> $filters
     */
    private function resolveStaged(Database $dbForDatabases, string $collectionId, array $staged, array $filters): StagedDocuments
    {
        $ids = \array_map(\strval(...), \array_keys($staged));

        $chunk = \max(1, $dbForDatabases->getMaxQueryValues());

        $stored = [];
        foreach (\array_chunk($ids, $chunk) as $batch) {
            foreach ($dbForDatabases->find($collectionId, [Query::equal('$id', $batch), Query::limit(\count($batch))]) as $row) {
                $stored[$row->getId()] = $row;
            }
        }

        $storedMatches = [];
        foreach (\array_chunk(\array_map(\strval(...), \array_keys($stored)), $chunk) as $batch) {
            foreach ($dbForDatabases->find($collectionId, [...$filters, Query::equal('$id', $batch), Query::limit(\count($batch))]) as $row) {
                $storedMatches[$row->getId()] = true;
            }
        }

        $filterAttributes = $this->filterAttributes($filters);
        $documents = $matches = $pending = [];
        foreach ($staged as $id => $docState) {
            $id = (string) $id;
            if (!$docState['exists']) {
                continue;
            }

            $changes = $docState['document'];
            $row = $stored[$id] ?? null;
            if ($row === null && $docState['action'] === 'update') {
                continue;
            }

            if ($row === null || $docState['action'] === 'create') {
                $document = $this->increment(new Document($changes->getArrayCopy()), $docState);
                $document->setAttribute('$id', $id);
                $pending[$id] = \count($pending);
            } else {
                $document = $this->merge(clone $row, $docState);
            }

            $changed = [...\array_keys($changes->getAttributes()), ...\array_keys($docState['increments'] ?? [])];
            $touched = \array_intersect($changed, $filterAttributes) !== [];
            $documents[$id] = $document;
            $matches[$id] = isset($pending[$id]) || $touched
                ? $this->documentMatchesFilters($document, $filters)
                : isset($storedMatches[$id]);
        }

        return new StagedDocuments($documents, $matches, $pending, $storedMatches);
    }

    /**
     * The order a read returns rows in, with the $sequence tie break the database adds.
     *
     * @return list<array{string, OrderDirection}>
     */
    private function orders(ParsedQuery $parsed): array
    {
        $orders = [];
        foreach ($parsed->orderAttributes as $position => $attribute) {
            $direction = $parsed->orderTypes[$position];
            if ($direction !== OrderDirection::Random) {
                $orders[] = [$attribute === '' ? '$sequence' : $attribute, $direction];
            }
        }

        $attributes = \array_column($orders, 0);
        if (!\in_array('$id', $attributes, true) && !\in_array('$sequence', $attributes, true)) {
            $leading = $orders[0] ?? null;
            $orders[] = ['$sequence', $leading !== null && \in_array($leading[0], ['$createdAt', '$updatedAt'], true) ? $leading[1] : OrderDirection::Asc];
        }

        return $orders;
    }

    /**
     * Order attributes a read selects away, selected for the merge and removed from the rows again.
     *
     * @param list<array{string, OrderDirection}> $orders
     * @return list<string>
     */
    private function selectOrderAttributes(ParsedQuery $parsed, array $orders): array
    {
        if ($parsed->selections === []) {
            return [];
        }

        $selected = [];
        foreach ($parsed->selections as $selection) {
            \array_push($selected, ...$selection->getValues());
        }
        if (\in_array('*', $selected, true)) {
            return [];
        }

        $missing = [];
        foreach ($orders as [$attribute]) {
            if (!\str_starts_with($attribute, '$') && !\in_array($attribute, $selected, true)) {
                $missing[] = $attribute;
            }
        }

        return \array_values(\array_unique($missing));
    }

    /**
     * The cursor the stored rows are read past: the cursor row as the staged writes leave it, placed after every stored
     * row when it is staged and not stored yet, as it will be once committed.
     *
     * @param list<array{string, OrderDirection}> $orders
     */
    private function storedCursor(string $collectionId, string $id, Document $document, array $orders, ?int $pending): Document
    {
        $cursor = new Document([
            '$id' => $id,
            '$collection' => $collectionId,
            '$sequence' => $pending === null ? $document->getSequence() : (string) PHP_INT_MAX,
        ]);

        foreach ($orders as [$attribute]) {
            if ($attribute === '$sequence') {
                continue;
            }
            $value = $document->getAttribute($attribute);
            if ($value === null && $pending !== null && \in_array($attribute, ['$createdAt', '$updatedAt'], true)) {
                $value = self::PENDING_TIMESTAMP;
            }
            $cursor->setAttribute($attribute, $value);
        }

        return $cursor;
    }

    /**
     * @param list<array{string, OrderDirection}> $orders
     * @return list<array{array{int, mixed, int}, OrderDirection}>
     */
    private function sortKey(Document $document, array $orders, ?int $pending): array
    {
        $key = [];
        foreach ($orders as [$attribute, $direction]) {
            $value = $attribute === '$sequence' ? null : $document->getAttribute($attribute);
            $key[] = [match (true) {
                $pending !== null && ($attribute === '$sequence' || ($value === null && \in_array($attribute, ['$createdAt', '$updatedAt'], true))) => [2, 0, $pending],
                $attribute === '$sequence' => [1, (int) $document->getSequence(), 0],
                $value === null => [0, 0, 0],
                default => [1, $value, 0],
            }, $direction];
        }

        return $key;
    }

    /**
     * @param list<array{array{int, mixed, int}, OrderDirection}> $a
     * @param list<array{array{int, mixed, int}, OrderDirection}> $b
     */
    private function compareKeys(array $a, array $b): int
    {
        foreach ($a as $position => [$value, $direction]) {
            $comparison = $value <=> $b[$position][0];
            if ($comparison !== 0) {
                return $direction === OrderDirection::Desc ? -$comparison : $comparison;
            }
        }

        return 0;
    }

    /**
     * @param array<Query> $filters
     * @return list<string>
     */
    private function filterAttributes(array $filters): array
    {
        $attributes = [];
        foreach ($filters as $filter) {
            match ($filter->getMethod()) {
                Method::And, Method::Or => \array_push($attributes, ...$this->filterAttributes($filter->getValues())),
                Method::Exists, Method::NotExists => \array_push($attributes, ...\array_map(\strval(...), $filter->getValues())),
                default => $attributes[] = $filter->getAttribute(),
            };
        }

        return $attributes;
    }

    /**
     * Staged changes overlay documents by ID, and an aggregated row has none to overlay.
     *
     * @param array<Query> $queries
     * @throws Exception\Query
     */
    private function assertNotAggregated(array $queries): void
    {
        if (Query::groupByType($queries)->isAggregation()) {
            throw new Exception\Query("Aggregate and groupBy queries cannot read a transaction's uncommitted changes. Run them outside the transaction.");
        }
    }

    /**
     * Apply bulk upsert to documents in transaction state
     *
     * This merges partial upsert data with full documents from transaction state,
     * preventing validation errors when upserting documents created in the same transaction.
     *
     * @param string $collectionId Collection ID
     * @param array $documents Array of Document objects to upsert (can be partial)
     * @param array &$state Transaction state (passed by reference)
     * @return array Merged documents ready for database upsert
     */
    public function applyBulkUpsertToState(
        string $collectionId,
        array $documents,
        array &$state
    ): array {
        $mergedDocuments = [];

        foreach ($documents as $doc) {
            if (!($doc instanceof Document)) {
                continue;
            }

            $docId = $doc->getId();
            if (!$docId) {
                continue;
            }

            if (isset($state[$collectionId][$docId])) {
                foreach ($doc->getArrayCopy() as $key => $value) {
                    if ($key !== '$id') {
                        $state[$collectionId][$docId]->setAttribute($key, $value);
                    }
                }
                $mergedDocuments[] = $state[$collectionId][$docId];
            } else {
                $mergedDocuments[] = $doc;
            }
        }

        return $mergedDocuments;
    }

    /**
     * The staged view of a transaction for a permission pre-check (Database::authorizeCreate() and
     * authorizeUpdate()): given a collection identifier and a document ID, an empty document when the staged writes
     * delete it, the document as they leave it, read without the caller's permissions, or null when they leave it
     * as stored. $pending are operations of the same request, staged before the one being checked and not stored yet.
     *
     * @param array<Document> $pending
     * @return callable(string, string): ?Document
     */
    public function stagedView(Document $database, Document $transaction, array $pending = []): callable
    {
        $state = null;

        return function (string $collection, string $id) use ($database, $transaction, $pending, &$state): ?Document {
            $state ??= $this->replay([...$this->getLogs($transaction), ...$pending]);

            $staged = $state[$collection][$id] ?? null;
            if ($staged === null) {
                return null;
            }
            if (!$staged['exists']) {
                return new Document();
            }
            if ($staged['action'] === 'create') {
                return new Document($staged['document']->getArrayCopy());
            }

            $stored = $this->authorization->skip(fn (): Document => $this->dbForDatabases($database)->getDocument($collection, $id));
            if ($stored->isEmpty()) {
                return $this->increment(new Document($staged['document']->getArrayCopy()), $staged);
            }

            return $this->merge($stored, $staged);
        };
    }

    /**
     * @param array<string> $documentIds
     * @param array<Document> $pending
     * @return array<string, string>
     */
    public function getStoredVersions(Document $database, Document $transaction, string $collectionId, array $documentIds, array $pending = []): array
    {
        $operations = \array_filter(
            [...$this->getLogs($transaction), ...$pending],
            static fn (Document|array $operation): bool => !\in_array($operation['action'], ['increment', 'decrement'], true),
        );
        $state = $this->replay($operations);
        $untouched = \array_values(\array_unique(\array_filter(
            $documentIds,
            static fn (string $documentId): bool => !isset($state[$collectionId][$documentId]),
        )));
        if ($untouched === []) {
            return [];
        }

        $dbForDatabases = $this->dbForDatabases($database);
        $versions = [];

        foreach (\array_chunk($untouched, \max(1, $dbForDatabases->getMaxQueryValues())) as $chunk) {
            $stored = $this->authorization->skip(fn (): array => $dbForDatabases->find($collectionId, [
                Query::equal(Document::ID, $chunk),
                Query::select([Document::ID, Document::UPDATED_AT]),
                Query::limit(\count($chunk)),
            ]));

            foreach ($stored as $document) {
                $updatedAt = $document->getUpdatedAt();
                if ($updatedAt !== null) {
                    $versions[$document->getId()] = $updatedAt;
                }
            }
        }

        return $versions;
    }

    /**
     * Get the current state of a transaction by replaying its operations
     *
     * @param string $transactionId Transaction ID
     * @param array<Document> $pending Operations of the same request, replayed after the stored ones
     * @return array State array with structure: [collectionId => [docId => ['action' => ..., 'document' => ..., 'exists' => ...]]]
     * @throws Exception
     * @throws Exception\Query
     * @throws Timeout
     */
    private function getTransactionState(string $transactionId, array $pending = []): array
    {
        $roles = $this->authorization->getRoles();

        // Staged operations are only visible to the transaction owner, API keys and privileged users.
        $transaction = ($this->user->isKey($roles) || $this->user->isPrivileged($roles))
            ? $this->authorization->skip(fn () => $this->dbForProject->getDocument('transactions', $transactionId))
            : $this->dbForProject->getDocument('transactions', $transactionId);
        if ($transaction->isEmpty() || $transaction->getAttribute('status') !== 'pending') {
            return [];
        }

        return $this->replay([...$this->getLogs($transaction), ...$pending]);
    }

    /**
     * The operations stored for a transaction, read once per request: the endpoints stage their own operations only
     * after their last read, and pass the ones a read must see as pending.
     *
     * @return array<Document>
     * @throws Exception
     * @throws Exception\Query
     * @throws Timeout
     */
    private function getLogs(Document $transaction): array
    {
        return $this->logs[(string) $transaction->getSequence()] ??= $this->authorization->skip(fn (): array => $this->dbForProject->find('transactionLogs', [
            Query::equal('transactionInternalId', [$transaction->getSequence()]),
            Query::orderAsc(),
            Query::limit(PHP_INT_MAX),
        ]));
    }

    private function dbForDatabases(Document $database): Database
    {
        return $this->databases[(string) $database->getSequence()] ??= ($this->getDatabasesDB)($database);
    }

    /**
     * The attribute an increment or decrement changes: TablesDB stages it as `column` and the legacy API as
     * `attribute`, and a transaction can be committed through either.
     *
     * @param array<string, mixed> $data
     */
    public static function attributeOf(array $data, string $key = 'attribute'): string
    {
        $fallback = $key === 'attribute' ? 'column' : 'attribute';

        return (string) ($data[$key] ?? $data[$fallback] ?? '');
    }

    /**
     * @param array<mixed> $documents
     * @return array<string>
     */
    public static function idsOf(array $documents): array
    {
        $ids = [];

        foreach ($documents as $document) {
            $id = match (true) {
                $document instanceof Document => $document->getAttribute(Document::ID),
                \is_array($document) => $document[Document::ID] ?? null,
                default => null,
            };

            if (\is_string($id) && $id !== '') {
                $ids[] = $id;
            }
        }

        return $ids;
    }

    /**
     * The state staged operations leave, keyed by collection and document ID. An increment or decrement of a value
     * the transaction has not staged is kept apart, in `increments`, as a change to add to the stored value.
     *
     * @param iterable<Document|array<string, mixed>> $operations
     * @return array<string, array<string, array<string, mixed>>>
     */
    private function replay(iterable $operations): array
    {
        $state = [];

        foreach ($operations as $operation) {
            $databaseInternalId = $operation['databaseInternalId'];
            $collectionInternalId = $operation['collectionInternalId'];
            $collectionId = "database_{$databaseInternalId}_collection_{$collectionInternalId}";
            $documentId = $operation['documentId'];
            $action = $operation['action'];
            $data = $operation['data'];

            if ($data instanceof Document) {
                $data = $data->getArrayCopy();
            }

            switch ($action) {
                case 'create':
                    $docId = $documentId ?? ($data['$id'] ?? null);
                    if ($docId) {
                        if (!isset($data['$id'])) {
                            $data['$id'] = $docId;
                        }
                        $state[$collectionId][$docId] = [
                            'action' => 'create',
                            'document' => new Document($data),
                            'exists' => true
                        ];
                    }
                    break;

                case 'update':
                    if (isset($state[$collectionId][$documentId])) {
                        $existingDocument = $state[$collectionId][$documentId]['document'];
                        foreach ($data as $key => $value) {
                            if ($key !== '$id') {
                                $existingDocument->setAttribute($key, $value);
                                unset($state[$collectionId][$documentId]['increments'][$key]);
                            }
                        }
                        // Only set action to 'update' if it's not already 'create' or 'upsert'
                        $currentAction = $state[$collectionId][$documentId]['action'];
                        if ($currentAction !== 'create' && $currentAction !== 'upsert') {
                            $state[$collectionId][$documentId]['action'] = 'update';
                        }
                    } else {
                        $state[$collectionId][$documentId] = [
                            'action' => 'update',
                            'document' => new Document($data),
                            'exists' => true
                        ];
                    }
                    break;

                case 'upsert':
                    $docId = $documentId ?? ($data['$id'] ?? null);
                    if (!$docId) {
                        break;
                    }
                    $this->upsert($state, $collectionId, $docId, $data);
                    break;

                case 'delete':
                    $state[$collectionId][$documentId] = [
                        'action' => 'delete',
                        'exists' => false
                    ];
                    break;

                case 'increment':
                case 'decrement':
                    $attribute = self::attributeOf($data);
                    $entry = $state[$collectionId][$documentId] ?? [
                        'action' => 'update',
                        'document' => new Document(),
                        'exists' => true
                    ];
                    if ($attribute === '' || !$entry['exists']) {
                        break;
                    }

                    $value = $data['value'] ?? 1;
                    $delta = $action === 'increment' ? $value : -$value;
                    $document = $entry['document'];
                    if ($entry['action'] === 'create' || $document->offsetExists($attribute)) {
                        $document->setAttribute($attribute, ($document->getAttribute($attribute) ?? 0) + $delta);
                    } else {
                        $entry['increments'][$attribute] = ($entry['increments'][$attribute] ?? 0) + $delta;
                    }
                    $state[$collectionId][$documentId] = $entry;
                    break;

                case 'bulkCreate':
                    if (\is_array($data)) {
                        foreach ($data as $doc) {
                            if ($doc instanceof Document) {
                                $doc = $doc->getArrayCopy();
                            }
                            if (empty($doc['$id'])) {
                                continue;
                            }
                            $state[$collectionId][$doc['$id']] = [
                                'action' => 'create',
                                'document' => new Document($doc),
                                'exists' => true
                            ];
                        }
                    }
                    break;

                case 'bulkUpdate':
                    if (isset($data['queries']) && isset($data['data'])) {
                        $queries = Query::parseQueries($data['queries'] ?? []);
                        $updateData = $data['data'];

                        foreach ($state[$collectionId] ?? [] as $docId => $entry) {
                            if (!$entry['exists']) {
                                continue;
                            }

                            $document = $entry['document'];
                            $filters = $this->extractFilters($queries);

                            if ($this->documentMatchesFilters($document, $filters)) {
                                foreach ($updateData as $key => $value) {
                                    if ($key !== '$id') {
                                        $document->setAttribute($key, $value);
                                        unset($state[$collectionId][$docId]['increments'][$key]);
                                    }
                                }

                                $currentAction = $state[$collectionId][$docId]['action'];
                                if ($currentAction !== 'create' && $currentAction !== 'upsert') {
                                    $state[$collectionId][$docId]['action'] = 'update';
                                }
                            }
                        }
                    }
                    break;

                case 'bulkUpsert':
                    if (\is_array($data)) {
                        foreach ($data as $doc) {
                            if ($doc instanceof Document) {
                                $doc = $doc->getArrayCopy();
                            }

                            $docId = $doc['$id'] ?? null;
                            if (!$docId) {
                                continue;
                            }

                            $this->upsert($state, $collectionId, $docId, $doc);
                        }
                    }
                    break;

                case 'bulkDelete':
                    if (isset($data['queries'])) {
                        $queries = Query::parseQueries($data['queries'] ?? []);
                        $filters = $this->extractFilters($queries);

                        foreach ($state[$collectionId] ?? [] as $docId => $entry) {
                            if (!$entry['exists']) {
                                continue;
                            }

                            $document = $entry['document'];
                            if ($this->documentMatchesFilters($document, $filters)) {
                                $state[$collectionId][$docId] = [
                                    'action' => 'delete',
                                    'exists' => false
                                ];
                            }
                        }
                    }
                    break;
            }
        }

        return $state;
    }

    /**
     * An upsert of one document, as commit applies it: laid over a staged document, or a new document when the
     * transaction deleted it, so reads do not merge the deleted stored row back in.
     *
     * @param array<string, array<string, array<string, mixed>>> $state
     * @param array<string, mixed> $data
     */
    private function upsert(array &$state, string $collectionId, string $documentId, array $data): void
    {
        $data['$id'] = $documentId;
        $entry = $state[$collectionId][$documentId] ?? null;

        if ($entry === null || !$entry['exists']) {
            $state[$collectionId][$documentId] = [
                'action' => $entry === null ? 'upsert' : 'create',
                'document' => new Document($data),
                'exists' => true
            ];
            return;
        }

        foreach ($data as $key => $value) {
            $entry['document']->setAttribute($key, $value);
            unset($state[$collectionId][$documentId]['increments'][$key]);
        }
    }

    /**
     * Apply projection (select) semantics from queries to a document
     *
     * @param Document $doc Document to apply projection to
     * @param array $queries Query array that may contain select queries
     * @return Document Projected document
     */
    private function applyProjection(Document $doc, array $queries): Document
    {
        if (empty($queries)) {
            return $doc;
        }

        $selections = [];
        $aliases = [];
        $distinct = false;
        foreach ($queries as $query) {
            $method = $query->getMethod();
            if ($method === Method::Distinct) {
                $distinct = true;
            } elseif ($method->isJoin()) {
                $aliases[$query->getAlias()] = true;
            } elseif ($method === Method::Select) {
                $values = $query->getValues();
                foreach ($values as $value) {
                    // Skip relationship selections (containing '.')
                    if (!\str_contains($value, '.')) {
                        $selections[] = $value;
                    }
                }
            }
        }

        if (empty($selections) || \in_array('*', $selections)) {
            return $doc;
        }

        $projected = new Document();

        if (!$distinct) {
            $projected->setAttribute('$id', $doc->getId());
            $projected->setAttribute('$collection', $doc->getCollection());
            $projected->setAttribute('$createdAt', $doc->getCreatedAt());
            $projected->setAttribute('$updatedAt', $doc->getUpdatedAt());
            if ($doc->offsetExists('$permissions')) {
                $projected->setAttribute('$permissions', $doc->getPermissions());
            }
        }

        foreach ($selections as $attribute) {
            if ($doc->offsetExists($attribute)) {
                $projected->setAttribute($attribute, $doc->getAttribute($attribute));
            }
        }

        foreach ($doc as $key => $value) {
            $dot = \strpos((string) $key, '.');
            if ($dot !== false && isset($aliases[\substr((string) $key, 0, $dot)])) {
                $projected->setAttribute((string) $key, $value);
            }
        }

        return $projected;
    }

    /**
     * Extract only filter queries from a query array
     *
     * @param array $queries Query array
     * @return array Filtered queries
     */
    private function extractFilters(array $queries): array
    {
        return Query::groupByType($queries)->filters;
    }

    /**
     * Check if a document matches filter queries. A filter evaluated only by the engine (search, regex, spatial,
     * vector, JSON, elemMatch) does not match a staged value.
     *
     * @param Document $doc Document to check
     * @param array $filters Pre-filtered Query filters (use extractFilters first)
     * @return bool True if document matches all filters
     */
    private function documentMatchesFilters(Document $doc, array $filters): bool
    {
        if (empty($filters)) {
            return true;
        }

        foreach ($filters as $filter) {
            $attribute = $filter->getAttribute();
            $values = $filter->getValues();
            $docValue = $doc->getAttribute($attribute);

            switch ($filter->getMethod()) {
                case Method::And:
                    if (!$this->documentMatchesFilters($doc, $values)) {
                        return false;
                    }
                    break;

                case Method::Or:
                    $matches = false;
                    foreach ($values as $value) {
                        if ($this->documentMatchesFilters($doc, [$value])) {
                            $matches = true;
                            break;
                        }
                    }
                    if (!$matches) {
                        return false;
                    }
                    break;

                case Method::NotContains:
                    foreach ($values as $value) {
                        if ($this->containsValue($docValue, $value)) {
                            return false;
                        }
                    }
                    break;

                case Method::ContainsAll:
                    foreach ($values as $value) {
                        if (!$this->containsValue($docValue, $value)) {
                            return false;
                        }
                    }
                    break;

                case Method::NotStartsWith:
                    if (\is_string($docValue) && \str_starts_with($docValue, (string) $values[0])) {
                        return false;
                    }
                    break;

                case Method::NotEndsWith:
                    if (\is_string($docValue) && \str_ends_with($docValue, (string) $values[0])) {
                        return false;
                    }
                    break;

                case Method::NotBetween:
                    if ($docValue === null || ($docValue >= $values[0] && $docValue <= $values[1])) {
                        return false;
                    }
                    break;

                case Method::Exists:
                    foreach ($values as $value) {
                        if (!$doc->offsetExists((string) $value) || $doc->getAttribute((string) $value) === null) {
                            return false;
                        }
                    }
                    break;

                case Method::NotExists:
                    foreach ($values as $value) {
                        if ($doc->getAttribute((string) $value) !== null) {
                            return false;
                        }
                    }
                    break;

                case Method::Equal:
                    if (!\in_array($docValue, $values)) {
                        return false;
                    }
                    break;

                case Method::NotEqual:
                    if (\in_array($docValue, $values)) {
                        return false;
                    }
                    break;

                case Method::Contains:
                case Method::ContainsAny:
                    $matches = false;
                    foreach ($values as $value) {
                        if ($this->containsValue($docValue, $value)) {
                            $matches = true;
                            break;
                        }
                    }
                    if (!$matches) {
                        return false;
                    }
                    break;

                case Method::StartsWith:
                    $matches = false;
                    foreach ($values as $value) {
                        if (\is_string($docValue) && \str_starts_with($docValue, $value)) {
                            $matches = true;
                            break;
                        }
                    }
                    if (!$matches) {
                        return false;
                    }
                    break;

                case Method::EndsWith:
                    $matches = false;
                    foreach ($values as $value) {
                        if (\is_string($docValue) && \str_ends_with($docValue, $value)) {
                            $matches = true;
                            break;
                        }
                    }
                    if (!$matches) {
                        return false;
                    }
                    break;

                case Method::GreaterThan:
                    if ($docValue === null || !($docValue > $values[0])) {
                        return false;
                    }
                    break;

                case Method::GreaterThanEqual:
                    if ($docValue === null || !($docValue >= $values[0])) {
                        return false;
                    }
                    break;

                case Method::LessThan:
                    if ($docValue === null || !($docValue < $values[0])) {
                        return false;
                    }
                    break;

                case Method::LessThanEqual:
                    if ($docValue === null || !($docValue <= $values[0])) {
                        return false;
                    }
                    break;

                case Method::IsNull:
                    if (!\is_null($docValue)) {
                        return false;
                    }
                    break;

                case Method::IsNotNull:
                    if (\is_null($docValue)) {
                        return false;
                    }
                    break;

                case Method::Between:
                    if ($docValue === null || !($docValue >= $values[0] && $docValue <= $values[1])) {
                        return false;
                    }
                    break;

                default:
                    return false;
            }
        }

        return true;
    }

    private function containsValue(mixed $haystack, mixed $needle): bool
    {
        if (\is_array($haystack)) {
            return \in_array($needle, $haystack);
        }

        return \is_string($haystack) && \is_string($needle) && \str_contains($haystack, $needle);
    }
}
