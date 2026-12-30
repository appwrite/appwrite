<?php

namespace Appwrite\Network\Validator;

use Utopia\Validator\Validator;

/**
 * ID that correlates a request across services and the jobs it queues, as the X-Request-Id header
 * carries it: 8 to 128 ASCII letters, digits, `.`, `_`, `:` or `-`.
 */
class RequestId extends Validator
{
    private const int MIN = 8;

    private const int MAX = 128;

    private const string SYMBOLS = '._:-';

    public function getDescription(): string
    {
        return 'Value must be 8 to 128 characters of letters, digits, ".", "_", ":" or "-".';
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

        $length = \strlen($value);
        if ($length < self::MIN || $length > self::MAX) {
            return false;
        }

        // ctype_alnum() follows the locale, so letters and digits are checked as ASCII ranges.
        for ($i = 0; $i < $length; $i++) {
            $char = $value[$i];
            $valid = ($char >= 'a' && $char <= 'z')
                || ($char >= 'A' && $char <= 'Z')
                || ($char >= '0' && $char <= '9')
                || \str_contains(self::SYMBOLS, $char);

            if (!$valid) {
                return false;
            }
        }

        return true;
    }
}
