<?php

namespace Appwrite\Network;

use Utopia\System\System;

final readonly class InternalHosts
{
    public const string VARIABLE_JOBS_ENDPOINT = '_APP_JOBS_ENDPOINT';
    public const string VARIABLE_MIGRATION_HOST = '_APP_MIGRATION_HOST';
    public const string VARIABLE_DOMAIN = '_APP_DOMAIN';
    public const string VARIABLE_CONSOLE_DOMAIN = '_APP_CONSOLE_DOMAIN';

    private const string UNSET = '0';
    private const string SCHEME_SEPARATOR = '://';
    private const string BARE_HOST_SCHEME = 'http://';
    private const string PORT_SEPARATOR = ':';
    private const string ADDRESS_OPENING = '[';
    private const string ADDRESS_CLOSING = ']';
    private const string NON_AUTHORITY_CHARACTERS = '@/?#';
    private const string DIGITS = '0123456789';
    private const int PORT_MINIMUM = 1;
    private const int PORT_MAXIMUM = 65535;

    /**
     * @param list<string> $hosts lower-cased host names, IPv6 addresses in brackets
     */
    public function __construct(
        public array $hosts,
    ) {
    }

    public static function fromEnvironment(): self
    {
        $internal = self::configured([self::VARIABLE_JOBS_ENDPOINT, self::VARIABLE_MIGRATION_HOST]);
        $public = self::configured([self::VARIABLE_DOMAIN, self::VARIABLE_CONSOLE_DOMAIN]);

        return new self(\array_values(\array_diff($internal, $public)));
    }

    public function contains(string $hostname): bool
    {
        return \in_array(\strtolower($hostname), $this->hosts, true);
    }

    public function matches(string $authority, string $forwardedProtocol): bool
    {
        // Traefik sets X-Forwarded-Proto on every request it proxies, so only a direct request on the Docker network arrives without it.
        if ($forwardedProtocol !== '') {
            return false;
        }

        $name = self::name($authority);

        return $name !== null && $this->contains($name);
    }

    /**
     * @param list<string> $variables
     * @return list<string>
     */
    private static function configured(array $variables): array
    {
        $hosts = \array_map(
            static fn (string $variable): string => self::host(System::getEnv($variable, '')),
            $variables,
        );

        return \array_values(\array_unique(\array_filter(
            $hosts,
            static fn (string $host): bool => $host !== '' && $host !== self::UNSET,
        )));
    }

    private static function host(string $value): string
    {
        $value = \trim($value);

        if ($value === '') {
            return '';
        }

        $url = \str_contains($value, self::SCHEME_SEPARATOR) ? $value : self::BARE_HOST_SCHEME . $value;

        return \strtolower((string) \parse_url($url, PHP_URL_HOST));
    }

    private static function name(string $authority): ?string
    {
        if ($authority === '' || \strpbrk($authority, self::NON_AUTHORITY_CHARACTERS) !== false) {
            return null;
        }

        if (\str_starts_with($authority, self::ADDRESS_OPENING)) {
            $closing = \strpos($authority, self::ADDRESS_CLOSING);
            if ($closing === false) {
                return null;
            }
            $length = $closing + 1;
        } else {
            $separator = \strpos($authority, self::PORT_SEPARATOR);
            $length = $separator === false ? \strlen($authority) : $separator;
        }

        $name = \substr($authority, 0, $length);
        $rest = \substr($authority, $length);

        if ($name === '') {
            return null;
        }

        if ($rest !== '' && (!\str_starts_with($rest, self::PORT_SEPARATOR) || !self::isPort(\substr($rest, 1)))) {
            return null;
        }

        return \strtolower($name);
    }

    private static function isPort(string $port): bool
    {
        return $port !== ''
            && \strspn($port, self::DIGITS) === \strlen($port)
            && (int) $port >= self::PORT_MINIMUM
            && (int) $port <= self::PORT_MAXIMUM;
    }
}
