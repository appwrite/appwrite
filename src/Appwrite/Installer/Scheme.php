<?php

namespace Appwrite\Installer;

use Appwrite\Network\Https;
use Utopia\Domains\Domain;

final readonly class Scheme
{
    public const string VARIABLE = Https::VARIABLE_FORCE;
    public const string ENABLED = Https::ENABLED;
    public const string DISABLED = Https::DISABLED;

    private const string PREFIX = 'http://';
    private const string LABEL_SEPARATOR = '.';
    private const string PORT_SEPARATOR = ':';
    private const string PORT_DEFAULT = '443';
    private const string BRACKETS = '[]';
    private const array UNCERTIFIABLE_TLDS = ['arpa', 'onion'];

    public static function defaultFor(string $hostname): bool
    {
        $host = \strtolower(\trim((string) \parse_url(self::PREFIX . \trim($hostname), PHP_URL_HOST), self::BRACKETS));

        if (!\str_contains($host, self::LABEL_SEPARATOR)) {
            return false;
        }

        try {
            $domain = new Domain($host);

            return $domain->isKnown()
                && !$domain->isTest()
                && $domain->getName() !== ''
                && !\in_array($domain->getTLD(), self::UNCERTIFIABLE_TLDS, true);
        } catch (\Throwable) {
            return false;
        }
    }

    public static function fromExisting(?string $value): bool
    {
        return Https::forces($value);
    }

    public static function carried(?string $value): string
    {
        return $value === null || $value === '' ? self::DISABLED : $value;
    }

    public static function nonstandard(?string $value): bool
    {
        return !\in_array(self::carried($value), [self::ENABLED, self::DISABLED], true);
    }

    public static function kept(bool $upgrade, ?string $value): ?string
    {
        return $upgrade && self::nonstandard($value) ? self::carried($value) : null;
    }

    public static function preset(bool $upgrade, string $hostname, string $value): bool
    {
        return $upgrade ? self::fromExisting($value) : self::defaultFor($hostname);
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
