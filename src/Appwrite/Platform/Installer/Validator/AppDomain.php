<?php

namespace Appwrite\Platform\Installer\Validator;

use Utopia\Validator\Validator;

/**
 * AppDomain
 *
 * Validates an app domain input: hostname, IP, localhost,
 * or IPv6 bracket notation with optional port (e.g. [::1]:8080).
 */
class AppDomain extends Validator
{
    public function getDescription(): string
    {
        return 'Value must be a valid hostname, IP address, or bracket-notation IPv6 address with optional port';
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
        if (!is_string($value)) {
            return false;
        }

        $value = trim($value);
        if ($value === '') {
            return false;
        }

        $host = $value;
        $port = null;

        if (str_starts_with($value, '[')) {
            $close = strrpos($value, ']');
            if ($close === false || $close === 1) {
                return false;
            }
            $host = substr($value, 1, $close - 1);
            $rest = substr($value, $close + 1);
            if ($rest !== '') {
                if ($rest[0] !== ':' || !ctype_digit(substr($rest, 1))) {
                    return false;
                }
                $port = substr($rest, 1);
            }
        } else {
            $parts = explode(':', $value);
            if (count($parts) > 2) {
                return false;
            }
            if (count($parts) === 2) {
                [$host, $port] = $parts;
            }
        }

        // A trailing colon with no digits (e.g. example.com:) is invalid —
        // the port was explicitly attempted but left empty.
        if ($port !== null) {
            if ($port === '') {
                return false;
            }

            $portInt = (int) $port;
            if ((string) $portInt !== $port || $portInt < 1 || $portInt > 65535) {
                return false;
            }
        }

        return $this->isValidDomain($host);
    }

    private function isValidDomain(string $value): bool
    {
        if ($value === 'localhost') {
            return true;
        }
        if (filter_var($value, FILTER_VALIDATE_IP) !== false) {
            return true;
        }
        return filter_var($value, FILTER_VALIDATE_DOMAIN, FILTER_FLAG_HOSTNAME) !== false;
    }
}
