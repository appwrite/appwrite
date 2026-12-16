<?php

namespace Appwrite\Database\Migration;

/**
 * A row sequence as a collection id embeds it: an integer on SQL, a UUIDv7 on MongoDB.
 */
final readonly class Sequence
{
    private const array UUID_GROUPS = [8, 4, 4, 4, 12];

    public static function isValid(string $value): bool
    {
        return self::isInteger($value) || self::isUuid($value);
    }

    private static function isInteger(string $value): bool
    {
        return \ctype_digit($value) && $value[0] !== '0';
    }

    private static function isUuid(string $value): bool
    {
        $groups = \explode('-', $value);

        if (\count($groups) !== \count(self::UUID_GROUPS) || $value !== \strtolower($value)) {
            return false;
        }

        foreach ($groups as $index => $group) {
            if (\strlen($group) !== self::UUID_GROUPS[$index] || !\ctype_xdigit($group)) {
                return false;
            }
        }

        return true;
    }
}
