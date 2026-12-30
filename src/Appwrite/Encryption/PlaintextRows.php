<?php

namespace Appwrite\Encryption;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception as DatabaseException;
use Utopia\Database\Query;

/**
 * Encrypts the rows written before an attribute got the `encrypt` filter, once it has it. The attribute must be one
 * {@see Plaintext} lists. A row that is encrypted already is left alone, so this can run again.
 */
final readonly class PlaintextRows
{
    public function __construct(private Database $database, private int $batch = 100)
    {
    }

    /**
     * @param list<string> $attributes
     * @return array{encrypted: int, skipped: array<string, string>} How many rows were encrypted, or without `$commit` would be, and why others could not be, by ID
     * @throws \LogicException when an attribute has no `encrypt` filter, and would be written as it is again
     */
    public function encrypt(string $collection, array $attributes, bool $commit = true): array
    {
        $filtered = [];
        foreach ($this->database->findCollection($collection)?->attributes() ?? [] as $attribute) {
            if (\in_array('encrypt', $attribute->filters, true)) {
                $filtered[] = $attribute->key;
            }
        }
        if ($commit && \array_diff($attributes, $filtered) !== []) {
            throw new \LogicException('Not encrypted: ' . $collection . '.' . \implode(', ' . $collection . '.', \array_diff($attributes, $filtered)));
        }

        return $this->database->getAuthorization()->skip(function () use ($collection, $attributes, $commit): array {
            $encrypted = 0;
            $skipped = [];
            $cursor = null;

            do {
                $queries = [Query::orderAsc('$sequence'), Query::limit($this->batch)];
                if ($cursor !== null) {
                    $queries[] = Query::cursorAfter($cursor);
                }
                // Raw, so a value shows whether it is encrypted
                $rows = $this->database->skipFilters(fn () => $this->database->find($collection, $queries));

                foreach ($rows as $row) {
                    if ($this->plain($row, $collection, $attributes) === []) {
                        continue;
                    }

                    try {
                        $encrypted += !$commit || $this->write($row->getId(), $collection, $attributes) ? 1 : 0;
                    } catch (DatabaseException $error) {
                        // Such as a row left by a deleted project, which has no key
                        $skipped[$row->getId()] = $error->getMessage();
                    }
                }

                // Only what the order reads: a query encodes its cursor, and the encrypt filter refuses a row without a project
                $last = \end($rows);
                $cursor = $last ? new Document(['$id' => $last->getId(), '$sequence' => $last->getSequence(), '$collection' => $collection]) : null;
            } while (\count($rows) === $this->batch);

            return ['encrypted' => $encrypted, 'skipped' => $skipped];
        });
    }

    /**
     * Locked from read to write, so a value changed since the row was listed is not overwritten with the old one.
     *
     * @param list<string> $attributes
     */
    private function write(string $id, string $collection, array $attributes): bool
    {
        return $this->database->withTransaction(function () use ($id, $collection, $attributes): bool {
            $raw = $this->database->skipFilters(fn () => $this->database->getDocument($collection, $id, forUpdate: true));
            $plain = $this->plain($raw, $collection, $attributes);
            if ($plain === []) {
                return false;
            }

            $this->database->withPreserveDates(true, fn () => $this->database->updateDocument($collection, $id, new Document([...$plain, '$updatedAt' => $raw->getUpdatedAt()])));

            return true;
        });
    }

    /**
     * The values of a raw row that are not encrypted, by attribute.
     *
     * @param list<string> $attributes
     * @return array<string, string>
     */
    private function plain(Document $raw, string $collection, array $attributes): array
    {
        $plain = [];
        foreach ($attributes as $attribute) {
            $value = $raw->getAttribute($attribute);
            if (\is_string($value) && Plaintext::accepts($collection, $attribute, $value)) {
                $plain[$attribute] = $value;
            }
        }

        return $plain;
    }
}
