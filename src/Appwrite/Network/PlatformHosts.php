<?php

namespace Appwrite\Network;

final readonly class PlatformHosts
{
    /**
     * @param list<string> $hostnames
     */
    public function __construct(
        private array $hostnames,
        private InternalHosts $internalHosts,
    ) {
    }

    /**
     * @param array<string, mixed> $platform
     */
    public static function fromPlatform(array $platform): self
    {
        return new self(
            \array_values($platform['hostnames'] ?? []),
            InternalHosts::fromEnvironment(),
        );
    }

    public function serves(string $hostname, string $host, string $forwardedProtocol): bool
    {
        return \in_array($hostname, $this->hostnames, true)
            || $this->internalHosts->matches($host, $forwardedProtocol);
    }

    /**
     * @return list<string>
     */
    public function reserved(): array
    {
        return \array_values(\array_unique([...$this->hostnames, ...$this->internalHosts->hosts]));
    }
}
