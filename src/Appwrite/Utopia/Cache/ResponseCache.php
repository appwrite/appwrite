<?php

namespace Appwrite\Utopia\Cache;

use Utopia\Cache\Adapter\Filesystem;
use Utopia\Cache\Adapter\Storage;
use Utopia\Cache\Cache;
use Utopia\Client\Pool;

/**
 * Where a route's cached response lives. Without a connection every key stays on the filesystem;
 * with one, a key goes to the device when its hash falls under the percentage, so raising the
 * percentage moves keys over gradually. A filesystem entry is copied to the device on its first
 * miss there.
 */
readonly class ResponseCache
{
    public function __construct(
        private string $root,
        private string $connection,
        private int $percent,
        private Pool $client,
    ) {
    }

    /**
     * @return array{Cache, ?Cache} the cache for this key, and what to read on its miss
     */
    public function get(string $key): array
    {
        $filesystem = new Cache(new Filesystem($this->root));

        if ($this->connection === '' || \crc32($key) % 100 >= $this->percent) {
            return [$filesystem, null];
        }

        return [new Cache(new Storage(\getDevice($this->root, $this->connection, $this->client))), $filesystem];
    }
}
