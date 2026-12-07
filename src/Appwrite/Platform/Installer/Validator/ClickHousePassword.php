<?php

namespace Appwrite\Platform\Installer\Validator;

use Utopia\Validator\Validator;

/**
 * A password for the bundled ClickHouse user, or empty to have one generated.
 *
 * Only URL-unreserved characters are allowed: the password is written into .env
 * and the ClickHouse DSNs, where other characters need escaping that some readers
 * of those DSNs do not undo.
 */
class ClickHousePassword extends Validator
{
    public const int MIN_LENGTH = 16;
    public const int MAX_LENGTH = 128;
    public const string CHARACTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~';

    public function getDescription(): string
    {
        return 'Value must be empty, or ' . self::MIN_LENGTH . ' to ' . self::MAX_LENGTH . ' characters of letters, digits, "-", "_", "." and "~"';
    }

    public function isArray(): bool
    {
        return false;
    }

    public function getType(): string
    {
        return self::TYPE_STRING;
    }

    public function isValid($value): bool
    {
        if (!\is_string($value)) {
            return false;
        }

        if ($value === '') {
            return true;
        }

        $length = \strlen($value);
        if ($length < self::MIN_LENGTH || $length > self::MAX_LENGTH) {
            return false;
        }

        return \strspn($value, self::CHARACTERS) === $length;
    }
}
