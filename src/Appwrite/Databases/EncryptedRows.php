<?php

namespace Appwrite\Databases;

use Appwrite\Utopia\Database\Attribute as AttributeDefinition;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * A list's rows whose encrypted values stay as they are stored until decrypt(), in the rows of the collection listed
 * and in the related rows nested in them. The list cache holds the rows in that form.
 *
 * Which values are encrypted comes from each collection's schema, never from the rows: a customer's JSON can hold any key.
 */
final readonly class EncryptedRows
{
    private const string FILTER = 'encrypt';

    /**
     * @param array<string, Collection> $collections the collections the rows can come from, by ID
     */
    private function __construct(
        private Database $database,
        private string $collectionId,
        private array $collections,
    ) {
    }

    /**
     * Null when no collection the rows come from has an encrypted attribute.
     *
     * @param Document $collection the catalog's collection, which tells one that needs no further read
     * @param string $collectionId the ID its rows are stored under
     * @param bool $related whether the list nests related rows
     */
    public static function of(Database $database, Document $collection, string $collectionId, bool $related): ?self
    {
        $related = $related && AttributeDefinition::relationships($collection) !== [];
        $encrypted = \array_any(
            $collection->getAttribute('attributes', []),
            static fn (Document $attribute): bool => \in_array(self::FILTER, (array) $attribute->getAttribute('filters', []), true),
        );
        if (!$related && !$encrypted) {
            return null;
        }

        $collections = [];
        $level = [$collectionId];
        for ($depth = 0; $level !== [] && $depth <= ($related ? Database::RELATION_MAX_DEPTH : 0); $depth++) {
            $next = [];
            foreach ($level as $id) {
                $definition = $database->findCollection($id);
                if ($definition === null) {
                    continue;
                }
                $collections[$id] = $definition;
                \array_push($next, ...\array_values(self::relationships($definition)));
            }
            $level = \array_diff(\array_unique($next), \array_keys($collections));
        }

        $rows = new self($database, $collectionId, $collections);

        return \array_any($collections, static fn (Collection $collection): bool => self::encrypted($collection) !== []) ? $rows : null;
    }

    /**
     * Whether the rows can be decrypted after they were read: another filter on an encrypted attribute would have
     * decoded the stored value.
     */
    public function isCacheable(): bool
    {
        return \array_all(
            $this->collections,
            static fn (Collection $collection): bool => \array_all(
                self::encrypted($collection),
                static fn (Attribute $attribute): bool => \array_values($attribute->filters) === [self::FILTER],
            ),
        );
    }

    /**
     * A hash of each collection's attributes, which are encrypted and where rows nest, so rows read under another schema
     * of any of the collections are never served by this one. Rust computes the same (crates/appwrite/databases/src/encrypted_rows.rs).
     */
    public function getSchema(): string
    {
        $schema = [];
        foreach ($this->collections as $id => $collection) {
            $schema[$id] = [
                \array_map(static fn (Attribute $attribute): string => $attribute->key, self::encrypted($collection)),
                \array_map(static fn (string $key, string $related): array => [$key, $related], \array_keys(self::relationships($collection)), self::relationships($collection)),
                \array_map(static fn (Attribute $attribute): string => $attribute->key, $collection->attributes()),
            ];
        }
        \ksort($schema, SORT_STRING);

        return \md5(\json_encode($schema, JSON_THROW_ON_ERROR));
    }

    /**
     * The rows $find reads, their encrypted values as stored.
     *
     * @param callable(): array<Document> $find
     * @return array<Document>
     */
    public function find(callable $find): array
    {
        return $this->database->skipFilters($find, [self::FILTER]);
    }

    /**
     * Decrypt the values of rows from find(), or of their copies from the cache, in place.
     *
     * @param array<Document> $rows
     */
    public function decrypt(array $rows): void
    {
        /** @var \SplObjectStorage<Document, null> $decrypted */
        $decrypted = new \SplObjectStorage();
        foreach ($rows as $row) {
            $this->decryptRow($this->collectionId, $row, $decrypted);
        }
    }

    /**
     * @param \SplObjectStorage<Document, null> $decrypted rows done: several parents can nest the same one
     */
    private function decryptRow(string $collectionId, Document $row, \SplObjectStorage $decrypted): void
    {
        if ($decrypted->offsetExists($row)) {
            return;
        }
        $decrypted->offsetSet($row);

        $collection = $this->collections[$collectionId]
            ?? throw new \LogicException("The schema of '{$collectionId}' was not read, so its rows cannot be decrypted.");

        // Only the encrypted values the row has: decode() would add the attributes a select left out and move others
        $keys = [];
        $values = new Document(['$id' => $row->getId(), '$sequence' => $row->getSequence(), Document::TENANT => $row->getTenant()]);
        foreach (self::encrypted($collection) as $attribute) {
            $value = $row->getAttribute($attribute->key);
            if ($value !== null) {
                $keys[] = $attribute->key;
                $values->setAttribute($attribute->key, $value);
            }
        }
        if ($keys !== []) {
            $this->database->decode($collection, $values, $keys);
        }
        foreach ($keys as $key) {
            $row->setAttribute($key, $values->getAttribute($key));
        }

        foreach (self::relationships($collection) as $key => $relatedId) {
            $related = $row->getAttribute($key);
            foreach (\is_array($related) ? $related : [$related] as $nested) {
                if ($nested instanceof Document) {
                    $this->decryptRow($relatedId, $nested, $decrypted);
                }
            }
        }
    }

    /**
     * @return list<Attribute>
     */
    private static function encrypted(Collection $collection): array
    {
        return \array_values(\array_filter(
            $collection->attributes(),
            static fn (Attribute $attribute): bool => \in_array(self::FILTER, $attribute->filters, true),
        ));
    }

    /**
     * @return array<string, string> the related collection's ID, by relationship key
     */
    private static function relationships(Collection $collection): array
    {
        $relationships = [];
        foreach ($collection->attributes() as $attribute) {
            if ($attribute->relationship !== null) {
                $relationships[$attribute->key] = $attribute->relationship->relatedCollection;
            }
        }

        return $relationships;
    }
}
