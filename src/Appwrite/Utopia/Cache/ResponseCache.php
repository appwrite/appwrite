<?php

namespace Appwrite\Utopia\Cache;

use Utopia\Cache\Cache;

/**
 * Where a route's cached response lives. Without a device every key stays on the filesystem; with
 * one, a key goes to the device when its hash falls under the percentage, so raising the percentage
 * moves keys over gradually. A filesystem entry is copied to the device on its first miss there.
 */
readonly class ResponseCache
{
    public function __construct(
        private Cache $filesystem,
        private ?Cache $device,
        private int $percent,
    ) {
    }

    /**
     * @return array{Cache, ?Cache} the cache for this key, and what to read on its miss
     */
    public function get(string $key): array
    {
        if ($this->device === null || \crc32($key) % 100 >= $this->percent) {
            return [$this->filesystem, null];
        }

        return [$this->device, $this->filesystem];
    }
}
