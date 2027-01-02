<?php

namespace Appwrite\Encryption;

/**
 * Attributes that were stored as they are before they got the `encrypt` filter. Their rows are encrypted one by one, so
 * until all are, the filter also reads a value that is not encrypted. Rust keeps the same list (`database::plaintext`).
 */
final class Plaintext
{
    /** @var array<string, true> */
    private static array $attributes = ['webhooks.signatureKey' => true];

    public static function allow(string $collection, string $attribute): void
    {
        self::$attributes[$collection . '.' . $attribute] = true;
    }

    /**
     * Whether `$value` is a value of such an attribute that is not encrypted yet.
     */
    public static function accepts(string $collection, string $attribute, string $value): bool
    {
        if (!isset(self::$attributes[$collection . '.' . $attribute])) {
            return false;
        }

        $fields = \json_decode($value, true);

        // What every encrypted value has. Its `key` or `method` alone may be a field of the customer's own JSON
        return !\is_array($fields) || !\is_string($fields['data'] ?? null) || !\is_string($fields['iv'] ?? null) || !\is_string($fields['tag'] ?? null);
    }
}
