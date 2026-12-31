<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Fakes;

use Utopia\Cache\Adapter\Memory;

/**
 * An in-memory cache that keeps every field of a key, as Redis does, and records which keys are read.
 */
final class RecordingCache extends Memory
{
    /** @var list<string> */
    public array $loads = [];

    /** @var array<string, array<string, mixed>> */
    private array $fields = [];

    #[\Override]
    public function load(string $key, int $ttl, string $hash = ''): mixed
    {
        $this->loads[] = $key;

        return $this->fields[$key][$hash] ?? false;
    }

    #[\Override]
    public function save(string $key, array|string $data, string $hash = '', int $ttl = 0): bool|string|array
    {
        return $this->fields[$key][$hash] = $data;
    }

    #[\Override]
    public function purge(string $key, string $hash = ''): bool
    {
        unset($this->fields[$key]);

        return true;
    }
}
