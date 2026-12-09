<?php

namespace Appwrite\Database\Migration;

use PDO;
use PDOException;
use Swoole\Database\PDOProxy;
use Throwable;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Index as IndexException;
use Utopia\Database\Exception\Limit as LimitException;
use Utopia\Database\Index;
use Utopia\Database\PDO as DatabasePDO;
use Utopia\Database\Relationship;
use Utopia\Database\RelationshipDeleteAction;
use Utopia\Database\RelationshipSide;
use Utopia\Query\Schema\ColumnType;
use Utopia\Query\Schema\IndexType;

/**
 * Builds a project's tables on the shared destination from their source definitions,
 * under the destination names its scope translates them to. Every table is created
 * through the tenant-scoped destination handle, so its `_metadata` row carries the
 * project's tenant.
 *
 * A table is created without its relationships, so every collection of a database
 * exists before any relationship between them is: {@see relate()} links them, and
 * builds the indexes over relationship attributes, once all are created.
 */
final class Structure
{
    /**
     * MySQL/MariaDB error numbers: too many keys, key too long, too many columns,
     * row size too large.
     */
    private const array LIMIT_ERRORS = [1069, 1071, 1117, 1118];

    private const string MYSQL = 'mysql';

    private const array TEXTUAL = [
        ColumnType::String->value,
        ColumnType::Varchar->value,
        ColumnType::Text->value,
        ColumnType::MediumText->value,
        ColumnType::LongText->value,
    ];

    /**
     * @var array<string, true>
     */
    private array $discrepancies = [];

    /**
     * Create the destination table of a source collection with its attributes,
     * permissions and the indexes that touch no relationship attribute.
     *
     * A table too wide or too heavily keyed to create in one statement is grown the
     * way the source grew it: created empty, then given its attributes one at a time
     * in source order, then its indexes. An attribute that still does not fit is fatal,
     * since its values could not be copied; an index that does not fit is recorded and
     * left out.
     *
     * @return bool false when the destination already holds the table
     */
    public function create(Database $source, Database $destination, string $sourceId, string $destinationId): bool
    {
        return $this->unrestricted($source, $destination, function () use ($source, $destination, $sourceId, $destinationId): bool {
            if ($destination->findCollection($destinationId) !== null) {
                return false;
            }

            $metadata = $source->getCollection($sourceId);
            $attributes = $this->attributes($metadata);
            $indexes = $this->indexes($destination, $metadata, $destinationId, false);

            try {
                $destination->createCollection(Collection::create(
                    id: $destinationId,
                    attributes: \array_map(Attribute::fromDocument(...), $attributes),
                    indexes: \array_map(Index::fromDocument(...), $indexes),
                    permissions: $metadata->getPermissions(),
                    documentSecurity: (bool) $metadata->getAttribute('documentSecurity', true),
                ));
            } catch (Throwable $error) {
                if (!$this->limited($error)) {
                    throw $error;
                }

                $this->grow($destination, $metadata, $destinationId, $attributes, $indexes);
            }

            return true;
        });
    }

    /**
     * Create the relationships of a source collection whose other side the source still
     * holds and whose related collection has a destination table, parents first and each
     * two-way pair once, then the indexes over its relationship attributes. A relationship
     * created from either side already is left alone, so relating both collections of a
     * pair, in either order, creates it once.
     *
     * @throws Vanished when the source collection itself has no destination name
     */
    public function relate(Database $source, Database $destination, string $sourceId, Scope $scope): void
    {
        $this->unrestricted($source, $destination, function () use ($source, $destination, $sourceId, $scope): void {
            $metadata = $source->getCollection($sourceId);
            $destinationId = $scope->translate($sourceId);
            $carried = $this->carried($source, $destination, $metadata, $destinationId, $scope);

            foreach ([true, false] as $parents) {
                foreach ($carried as [$relationship, $related]) {
                    if ($this->parent($relationship) === $parents) {
                        $this->link($destination, $destinationId, $relationship, $related);
                    }
                }
            }

            $existing = [];
            foreach ($destination->getCollection($destinationId)->getAttribute('indexes', []) as $index) {
                $existing[$index->getId()] = true;
            }

            $relationships = $this->relationships($metadata);

            foreach ($this->indexes($destination, $metadata, $destinationId, true) as $index) {
                if (isset($existing[$index->getId()])) {
                    continue;
                }

                foreach ($index->getAttribute('attributes', []) as $attribute) {
                    $key = $this->key($attribute);
                    if (isset($relationships[$key]) && !isset($carried[$key])) {
                        $this->discrepancy($destinationId, "Index {$index->getId()} is not carried: relationship {$key} is not carried");
                        continue 2;
                    }
                }

                $this->index($destination, $destinationId, $index);
            }
        });
    }

    /**
     * What the tables could not be given as the source defines them, human-readable.
     *
     * @return list<string>
     */
    public function discrepancies(): array
    {
        return \array_keys($this->discrepancies);
    }

    /**
     * @param list<Document> $attributes
     * @param list<Document> $indexes
     */
    private function grow(Database $destination, Document $metadata, string $destinationId, array $attributes, array $indexes): void
    {
        $destination->createCollection(Collection::create(
            id: $destinationId,
            permissions: $metadata->getPermissions(),
            documentSecurity: (bool) $metadata->getAttribute('documentSecurity', true),
        ));

        foreach ($attributes as $attribute) {
            try {
                $destination->createAttribute($destinationId, Attribute::fromDocument($attribute));
            } catch (Throwable $error) {
                throw new \RuntimeException("Collection {$metadata->getId()} cannot hold attribute {$attribute->getId()} on the destination as {$destinationId}: {$error->getMessage()}", previous: $error);
            }
        }

        foreach ($indexes as $index) {
            $this->index($destination, $destinationId, $index);
        }
    }

    private function index(Database $destination, string $destinationId, Document $index): void
    {
        try {
            $destination->createIndex($destinationId, Index::fromDocument($index));
        } catch (Throwable $error) {
            if (!$this->limited($error, indexes: true)) {
                throw $error;
            }

            $this->discrepancy($destinationId, "Index {$index->getId()} is not carried: {$error->getMessage()}");
        }
    }

    /**
     * The relationships of the source collection the destination can be given. One whose
     * related collection has no destination name or table has nothing to point at there.
     * One whose other side the source no longer holds, see {@see Pair}, cannot be created
     * without giving the destination a side the source lacks.
     *
     * @return array<string, array{Document, string}> relationship and related destination collection, by key
     */
    private function carried(Database $source, Database $destination, Document $metadata, string $destinationId, Scope $scope): array
    {
        $carried = [];

        foreach ($this->relationships($metadata) as $key => $relationship) {
            $relatedId = (string) ($relationship->getAttribute('options', [])['relatedCollection'] ?? '');

            try {
                $related = $scope->translate($relatedId);
            } catch (Vanished $vanished) {
                $this->discrepancy($destinationId, "Relationship {$key} is not carried: {$vanished->getMessage()}");
                continue;
            }

            if (!Pair::intact($metadata->getId(), $relationship, $source->findCollection($relatedId) ?? new Document())) {
                $this->discrepancy($destinationId, "Relationship {$key} is not carried: its other side is missing from {$relatedId} on the source");
                continue;
            }

            if ($destination->findCollection($related) === null) {
                $this->discrepancy($destinationId, "Relationship {$key} is not carried: {$related} does not exist on the destination");
                continue;
            }

            $carried[$key] = [$relationship, $related];
        }

        return $carried;
    }

    /**
     * Create a relationship from its parent collection. A child side is created through
     * its parent, so the pair and its junction are named from the parent as the source's
     * were.
     */
    private function link(Database $destination, string $destinationId, Document $relationship, string $related): void
    {
        $options = $relationship->getAttribute('options', []);
        $twoWayKey = (string) ($options['twoWayKey'] ?? '');

        [$collection, $relatedCollection, $key, $twoWayKey] = $this->parent($relationship)
            ? [$destinationId, $related, $relationship->getId(), $twoWayKey]
            : [$related, $destinationId, $twoWayKey, $relationship->getId()];

        if (isset($this->relationships($destination->getCollection($collection))[$key])) {
            return;
        }

        $destination->createRelationship($collection, Relationship::fromArray([
            'relatedCollection' => $relatedCollection,
            'relationType' => $options['relationType'] ?? null,
            'twoWay' => (bool) ($options['twoWay'] ?? false),
            'key' => $key,
            'twoWayKey' => $twoWayKey,
            'onDelete' => $options['onDelete'] ?? RelationshipDeleteAction::Restrict->value,
        ]));
    }

    /**
     * The source indexes the destination is built with, fitted to it: those touching a
     * relationship attribute when $relational, else those touching none.
     *
     * An index naming an attribute the collection no longer has is left out: the engine
     * dropped it with the column. An index over an array attribute is left out of a
     * MySQL or MariaDB destination: keyed by tenant first, its multi-valued index holds no
     * entry for a row whose array is empty, so every such row vanishes from any query.
     *
     * @return list<Document>
     */
    private function indexes(Database $destination, Document $metadata, string $destinationId, bool $relational): array
    {
        $columns = [];
        $arrays = [];
        foreach ($metadata->getAttribute('attributes', []) as $attribute) {
            $columns[\strtolower($attribute->getId())] = true;
            if ($attribute->getAttribute('array', false) === true) {
                $arrays[\strtolower($attribute->getId())] = true;
            }
        }

        $relationships = $this->relationships($metadata);
        $mysql = $this->mysql($destination);
        $indexes = [];

        foreach ($metadata->getAttribute('indexes', []) as $index) {
            $touches = false;
            $array = false;

            foreach ($index->getAttribute('attributes', []) as $attribute) {
                $key = $this->key($attribute);
                if (!isset($columns[\strtolower($key)]) && !\str_starts_with($key, '$') && !\str_starts_with($key, '_')) {
                    continue 2;
                }

                $touches = $touches || isset($relationships[$key]);
                $array = $array || isset($arrays[\strtolower($key)]);
            }

            if ($touches !== $relational) {
                continue;
            }

            if ($array && $mysql) {
                $this->discrepancy($destinationId, "Index {$index->getId()} is not carried: it is over an array attribute, which MySQL cannot index per tenant");
                continue;
            }

            $indexes[] = $this->fit($destination, $index, $metadata);
        }

        return $indexes;
    }

    /**
     * The index as the destination can hold it. A shared pool keys every index by tenant
     * first, so its longest index is one character shorter than a dedicated pool's, and
     * definitions written before lengths were checked name longer ones still. The longest
     * attribute gives up what the index is over by.
     */
    private function fit(Database $destination, Document $index, Document $collection): Document
    {
        $index = $this->trimmed($index);
        $limit = $destination->getAdapter()->limits()->indexLength;
        if ($limit <= 0 || $index->getAttribute('type') === IndexType::Fulltext->value) {
            return $index;
        }

        $columns = [];
        foreach ($collection->getAttribute('attributes', []) as $column) {
            $columns[$column->getId()] = $column;
        }

        $lengths = $index->getAttribute('lengths', []) ?? [];
        $textual = [];
        $fixed = 0;

        foreach ($index->getAttribute('attributes', []) as $position => $attribute) {
            $column = $columns[(string) $attribute] ?? null;
            if ($column === null) {
                continue;
            }

            if ($column->getAttribute('array', false) === true) {
                $fixed += Database::MAX_ARRAY_INDEX_LENGTH;
                continue;
            }

            if (!\in_array($this->type($column), self::TEXTUAL, true)) {
                $fixed += 2;
                continue;
            }

            $size = Attribute::fromDocument($column)->resolvedSize();
            $textual[$position] = empty($lengths[$position]) ? $size : \min((int) $lengths[$position], $size);
        }

        $over = \array_sum($textual) + $fixed - $limit;
        if ($over <= 0 || $textual === []) {
            return $index;
        }

        while ($over > 0) {
            \arsort($textual);
            $longest = \array_key_first($textual);
            $cut = \min($over, $textual[$longest] - 1);
            if ($cut <= 0) {
                break;
            }
            $textual[$longest] -= $cut;
            $over -= $cut;
        }

        foreach ($index->getAttribute('attributes', []) as $position => $attribute) {
            $lengths[$position] = $textual[$position] ?? ($lengths[$position] ?? null);
        }

        return new Document([...$index->getArrayCopy(), 'lengths' => \array_values($lengths)]);
    }

    /**
     * An attribute deleted from an index it shared left its length and order behind, so
     * the index names more of them than it has attributes, which no destination takes.
     * The engine built it from the attributes that remain.
     */
    private function trimmed(Document $index): Document
    {
        $attributes = \count($index->getAttribute('attributes', []) ?? []);
        $lengths = $index->getAttribute('lengths', []) ?? [];
        $orders = $index->getAttribute('orders', []) ?? [];

        if (\count($lengths) <= $attributes && \count($orders) <= $attributes) {
            return $index;
        }

        $trimmed = clone $index;
        $trimmed->setAttribute('lengths', \array_slice($lengths, 0, $attributes));
        $trimmed->setAttribute('orders', \array_slice($orders, 0, $attributes));

        return $trimmed;
    }

    /**
     * @return list<Document> non-relationship attributes, in source order
     */
    private function attributes(Document $collection): array
    {
        return \array_values(\array_filter(
            $collection->getAttribute('attributes', []),
            fn (Document $attribute): bool => $this->type($attribute) !== ColumnType::Relationship->value,
        ));
    }

    /**
     * @return array<string, Document> relationship attributes by key
     */
    private function relationships(Document $collection): array
    {
        $relationships = [];

        foreach ($collection->getAttribute('attributes', []) as $attribute) {
            if ($this->type($attribute) === ColumnType::Relationship->value) {
                $relationships[$attribute->getId()] = $attribute;
            }
        }

        return $relationships;
    }

    private function parent(Document $relationship): bool
    {
        return ($relationship->getAttribute('options', [])['side'] ?? '') !== RelationshipSide::Child->value;
    }

    private function key(mixed $attribute): string
    {
        return \explode('.', (string) $attribute, 2)[0];
    }

    private function type(Document $column): string
    {
        $type = $column->getAttribute('type');

        return $type instanceof ColumnType ? $type->value : (string) $type;
    }

    private function mysql(Database $database): bool
    {
        $driver = $database->getAdapter()->getDriver();

        if (!$driver instanceof PDO && !$driver instanceof DatabasePDO && !$driver instanceof PDOProxy) {
            return false;
        }

        return $driver->getAttribute(PDO::ATTR_DRIVER_NAME) === self::MYSQL;
    }

    /**
     * Whether the engine refused the table, or with $indexes an index, for its size
     * rather than for anything wrong with it.
     */
    private function limited(Throwable $error, bool $indexes = false): bool
    {
        for ($cause = $error; $cause !== null; $cause = $cause->getPrevious()) {
            if ($cause instanceof LimitException || ($indexes && $cause instanceof IndexException)) {
                return true;
            }

            if ($cause instanceof PDOException && \in_array($cause->errorInfo[1] ?? null, self::LIMIT_ERRORS, true)) {
                return true;
            }
        }

        return false;
    }

    private function discrepancy(string $destinationId, string $issue): void
    {
        $this->discrepancies["{$destinationId}: {$issue}"] = true;
    }

    /**
     * @template T
     * @param callable(): T $callback
     * @return T
     */
    private function unrestricted(Database $source, Database $destination, callable $callback): mixed
    {
        return $source->getAuthorization()->skip(
            static fn (): mixed => $destination->getAuthorization()->skip($callback),
        );
    }
}
