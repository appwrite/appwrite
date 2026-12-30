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

        return !\is_array($fields) || (!isset($fields['key']) && !isset($fields['data'], $fields['method'], $fields['iv'], $fields['tag']));
    }
}
