<?php

namespace Appwrite\Network;

use Utopia\System\System;

final readonly class Https
{
    public const string SCHEME = Platform::SCHEME_HTTPS;
    public const string HEADER_FORWARDED_PROTOCOL = 'x-forwarded-proto';
    public const string ENABLED = 'enabled';
    public const string DISABLED = 'disabled';
    public const string VARIABLE_FORCE = '_APP_OPTIONS_FORCE_HTTPS';
    public const string VARIABLE_ROUTER_FORCE = '_APP_OPTIONS_ROUTER_FORCE_HTTPS';
    public const string LOCALHOST = 'localhost';

    private const string PORT_SEPARATOR = ':';

    /**
     * @param list<string> $localHosts
     */
    public function __construct(
        private bool $enforced,
        private array $localHosts,
        private InternalHosts $internalHosts,
    ) {
    }

    public static function fromEnvironment(string $port): self
    {
        return new self(
            self::enabled(),
            [self::LOCALHOST, self::LOCALHOST . self::PORT_SEPARATOR . $port],
            InternalHosts::fromEnvironment(),
        );
    }

    public static function forces(?string $value): bool
    {
        return $value === self::ENABLED;
    }

    public static function enabled(): bool
    {
        return self::forces(System::getEnv(self::VARIABLE_FORCE));
    }

    public static function scheme(): string
    {
        return self::enabled() ? Platform::SCHEME_HTTPS : Platform::SCHEME_HTTP;
    }

    public function refuses(string $protocol, string $host, string $forwardedProtocol): bool
    {
        return $this->enforced
            && $protocol !== self::SCHEME
            && !\in_array($host, $this->localHosts, true)
            && !$this->internalHosts->matches($host, $forwardedProtocol);
    }
}
