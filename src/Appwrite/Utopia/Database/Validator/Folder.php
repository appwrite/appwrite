<?php

namespace Appwrite\Utopia\Database\Validator;

use Utopia\Validator\Validator;

class Folder extends Validator
{
    public const MAX_LENGTH = 2048;

    private const string CONTROL_CHARACTERS = "\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B\x0C\x0D\x0E\x0F\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1A\x1B\x1C\x1D\x1E\x1F\x7F";

    public function getDescription(): string
    {
        return 'Folder must be `/`-separated segments without empty, `.`, or `..` segments, must not start with `/`, must not contain control characters, and must be at most ' . self::MAX_LENGTH . ' characters long including the trailing slash.';
    }

    public function isValid($value): bool
    {
        if (!\is_string($value)) {
            return false;
        }

        if ($value === '') {
            return true;
        }

        if (\strlen(self::normalize($value)) > self::MAX_LENGTH) {
            return false;
        }

        if (\strcspn($value, self::CONTROL_CHARACTERS) !== \strlen($value)) {
            return false;
        }

        if (\str_ends_with($value, '/')) {
            $value = \substr($value, 0, -1);
        }

        if ($value === '') {
            return false;
        }

        foreach (\explode('/', $value) as $segment) {
            if ($segment === '' || $segment === '.' || $segment === '..') {
                return false;
            }
        }

        return true;
    }

    /**
     * Canonical stored form: trailing slash when non-empty.
     */
    public static function normalize(string $value): string
    {
        if ($value === '') {
            return '';
        }

        return \str_ends_with($value, '/') ? $value : $value . '/';
    }

    public function isArray(): bool
    {
        return false;
    }

    public function getType(): string
    {
        return self::TYPE_STRING;
    }
}
