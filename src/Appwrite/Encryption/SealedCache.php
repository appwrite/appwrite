<?php

namespace Appwrite\Encryption;

use Appwrite\Auth\EncryptionKey;
use Utopia\Cache\Adapter;
use Utopia\Cache\Cache;

/**
 * Keeps short-lived credentials in the shared cache encrypted with the server key. Rust reads and writes the same
 * entries (`platform/sealed_cache.rs`). An entry that does not decrypt is a miss.
 */
final class SealedCache implements Adapter
{
    public const string PREFIX = 'sealed:';

    public function __construct(private readonly Cache $cache)
    {
    }

    public static function of(Cache $cache): Cache
    {
        return new Cache(new self($cache));
    }

    #[\Override]
    public function load(string $key, int $ttl, string $hash = ''): mixed
    {
        $stored = $this->cache->load(self::PREFIX . $key, $ttl, $hash);

        return \is_string($stored) ? Envelope::open($stored) ?? false : false;
    }

    #[\Override]
    public function save(string $key, array|string $data, string $hash = '', int $ttl = 0): bool|string
    {
        // Without a key the value is not cached, rather than cached as it is
        if (!\is_string($data) || EncryptionKey::current() === '') {
            return false;
        }

        return $this->cache->save(self::PREFIX . $key, Envelope::seal($data), $hash, $ttl) === false ? false : $data;
    }

    #[\Override]
    public function touch(string $key, string $hash = ''): bool
    {
        return $this->cache->touch(self::PREFIX . $key, $hash);
    }

    #[\Override]
    public function list(string $key): array
    {
        return $this->cache->list(self::PREFIX . $key);
    }

    #[\Override]
    public function purge(string $key, string $hash = ''): bool
    {
        return $this->cache->purge(self::PREFIX . $key, $hash);
    }

    /**
     * The entries share a cache with everything else, so they cannot be flushed on their own.
     */
    #[\Override]
    public function flush(): bool
    {
        return false;
    }

    #[\Override]
    public function ping(): bool
    {
        return $this->cache->ping();
    }

    #[\Override]
    public function getSize(): int
    {
        return $this->cache->getSize();
    }

    #[\Override]
    public function getName(?string $key = null): string
    {
        return 'sealed';
    }
}
