<?php

namespace Appwrite\Installer;

use Appwrite\Network\Https;
use Utopia\Domains\Domain;

final class Scheme
{
    public const string VARIABLE = Https::VARIABLE_FORCE;
    public const string ENABLED = Https::ENABLED;
    public const string DISABLED = Https::DISABLED;

    private const string PREFIX = 'http://';
    private const string PORT_SEPARATOR = ':';
    private const string PORT_DEFAULT = '443';
    private const string BRACKETS = '[]';

    public static function defaultFor(string $hostname): bool
    {
        $host = \trim((string) \parse_url(self::PREFIX . \trim($hostname), PHP_URL_HOST), self::BRACKETS);

        if ($host === '') {
            return false;
        }

        try {
            $domain = new Domain(\strtolower($host));

            return $domain->isKnown() && !$domain->isTest();
        } catch (\Throwable) {
            return false;
        }
    }

    /**
     * @param array<string, string> $variables
     */
    public static function fromExisting(array $variables): bool
    {
        return ($variables[self::VARIABLE] ?? '') === self::ENABLED;
    }

    public static function preset(bool $upgrade, string $hostname, string $value): bool
    {
        return $upgrade ? $value === self::ENABLED : self::defaultFor($hostname);
    }

    public static function value(bool $enabled): string
    {
        return $enabled ? self::ENABLED : self::DISABLED;
    }

    public static function redirects(bool $enabled, ?bool $previous, bool $previouslyRedirected, bool $explicit): bool
    {
        if (!$enabled) {
            return false;
        }

        if ($previous === null) {
            return true;
        }

        return $previouslyRedirected || !$previous || $explicit;
    }

    /**
     * @return array<string, string>
     */
    public static function headers(bool $enabled): array
    {
        return $enabled ? [Https::HEADER_FORWARDED_PROTOCOL => Https::SCHEME] : [];
    }

    public static function port(string $httpsPort): string
    {
        $separator = \strrpos($httpsPort, self::PORT_SEPARATOR);
        $port = \trim($separator === false ? $httpsPort : \substr($httpsPort, $separator + 1));

        return $port === self::PORT_DEFAULT ? '' : $port;
    }
}
