<?php

namespace Appwrite\Network;

use Utopia\System\System;

final readonly class RouterProtection
{
    public const string VARIABLE = '_APP_OPTIONS_ROUTER_PROTECTION';

    public function __construct(
        private bool $enabled,
        private InternalHosts $internalHosts,
    ) {
    }

    public static function fromEnvironment(): self
    {
        return new self(
            System::getEnv(self::VARIABLE, Https::DISABLED) === Https::ENABLED,
            InternalHosts::fromEnvironment(),
        );
    }

    /**
     * @param array<string> $platformHostnames
     */
    public function refuses(string $hostname, array $platformHostnames, string $host, string $forwardedProtocol): bool
    {
        return $this->enabled
            && !\in_array($hostname, $platformHostnames, true)
            && !$this->internalHosts->matches($host, $forwardedProtocol);
    }
}
