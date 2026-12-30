<?php

namespace Appwrite\Databases;

use Appwrite\Encryption\Envelope;
use Utopia\Database\Document;
use Utopia\Query\Schema\ColumnType;

/**
 * The `data` of a staged operation holds what the caller wrote, values of encrypted attributes and of related rows
 * included. It may be stored sealed, as one encrypted value under KEY, which no attribute can be named. The value names
 * its transaction, so one a caller stages, or copied from elsewhere, is not opened. Rust reads the same rows
 * (`transaction::logs()`).
 */
final class StagedData
{
    public const string KEY = '$sealed';

    /**
     * The operations with their data sealed, for those staged in one of `$collections` that has an encrypted attribute.
     * One with a relationship may hold related rows that do.
     *
     * @param array<Document> $operations
     * @param array<Document> $collections
     * @return array<Document>
     */
    public static function seal(array $operations, array $collections): array
    {
        $secret = [];
        foreach ($collections as $collection) {
            foreach ($collection->getAttribute('attributes', []) as $attribute) {
                if ($attribute->getAttribute('type') === ColumnType::Relationship->value || \in_array('encrypt', $attribute->getAttribute('filters', []), true)) {
                    $secret[(string) $collection->getSequence()] = true;
                    break;
                }
            }
        }

        return \array_map(static function (Document $operation) use ($secret): Document {
            $data = $operation->getAttribute('data');
            $data = $data instanceof Document ? $data->getArrayCopy() : $data;
            if (!isset($secret[(string) $operation->getAttribute('collectionInternalId', '')]) || !\is_array($data) || $data === []) {
                return $operation;
            }

            $value = ['transaction' => (string) $operation->getAttribute('transactionInternalId', ''), 'data' => $data];
            $sealed = clone $operation;

            return $sealed->setAttribute('data', [self::KEY => Envelope::seal(\json_encode($value, JSON_THROW_ON_ERROR))]);
        }, $operations);
    }

    /**
     * The operations with their data as it was staged. Data that is not sealed is left as it is.
     *
     * @param array<Document> $operations
     * @return array<Document>
     */
    public static function open(array $operations): array
    {
        foreach ($operations as $operation) {
            $data = $operation->getAttribute('data');
            if (!\is_array($data) || \array_keys($data) !== [self::KEY] || !\is_string($data[self::KEY])) {
                continue;
            }

            $opened = \json_decode(Envelope::open($data[self::KEY]) ?? '', true);
            $transaction = (string) $operation->getAttribute('transactionInternalId', '');
            if ($transaction !== '' && \is_array($opened) && ($opened['transaction'] ?? null) === $transaction && \is_array($opened['data'] ?? null)) {
                $operation->setAttribute('data', self::decoded($opened['data']));
            }
        }

        return $operations;
    }

    /**
     * As the `json` filter gives data that is not sealed: what has an `$id`, and such items, are documents.
     *
     * @param array<mixed> $data
     * @return Document|array<mixed>
     */
    private static function decoded(array $data): Document|array
    {
        if (\array_key_exists('$id', $data)) {
            return Document::fromStorage($data);
        }

        return \array_map(static fn (mixed $item): mixed => \is_array($item) && \array_key_exists('$id', $item) ? Document::fromStorage($item) : $item, $data);
    }
}
