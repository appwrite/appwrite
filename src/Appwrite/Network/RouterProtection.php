<?php

namespace Appwrite\Network;

use Utopia\System\System;

final readonly class RouterProtection
{
    public const string VARIABLE = '_APP_OPTIONS_ROUTER_PROTECTION';

    public function __construct(
        private bool $enabled,
        private PlatformHosts $hosts,
    ) {
    }

    public static function fromEnvironment(PlatformHosts $hosts): self
    {
        return new self(
            System::getEnv(self::VARIABLE, Https::DISABLED) === Https::ENABLED,
            $hosts,
        );
    }

    public function refuses(string $hostname, string $authority, string $forwardedProtocol): bool
    {
        return $this->enabled && !$this->hosts->serves($hostname, $authority, $forwardedProtocol);
    }
}
