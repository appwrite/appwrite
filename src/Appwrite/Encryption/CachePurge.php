<?php

namespace Appwrite\Encryption;

use Utopia\Console\Console;
use Utopia\Database\Attribute;

/**
 * Deletes the cached copies of rows that may hold encrypted values, for `bin/encryption --purge`. Releases that cached
 * these values decrypted left entries without an expiry, which nothing else removes. Everything deleted is read from
 * the database again on its next use.
 *
 * Whole keys are deleted, whichever release wrote them. Any other key stays: rate limits, collection definitions,
 * the `#state` and `#epoch` records that tell stale entries apart, and documents without encrypted values.
 *
 * Run it once no server on such a release is left: one that is still running can write such an entry again.
 */
class CachePurge
{
    /** `<name>-cache-<host>:<database>:<namespace>:<tenant>:collection:<collection>:<document>`, by `Database::getCacheBaseKeys()` */
    public const string DOCUMENTS = 'documents';

    /** `<name>-cache:<host>:<namespace>:<tenant>:database:<database>:collection:<collection>`, by the row list endpoints */
    public const string LISTS = 'lists';

    /** Narrows the scan to both patterns; getName() decides, as a glob cannot leave keys out */
    private const string KEYS = '*-cache*:collection:*';

    /**
     * Deletes a key that holds a value, returning the bytes of its values, or -1 for a key without one: it only has
     * a version or the marker that keeps a read from caching a row as it was before a write, and deleting the marker
     * would let it. One script, as a write can put the marker there at any time.
     */
    private const string PURGE = <<<'LUA'
        local bytes = -1
        for _, field in ipairs(redis.call('HKEYS', KEYS[1])) do
            if string.sub(field, 1, 9) ~= '__utopia_' then
                bytes = math.max(bytes, 0) + redis.call('HSTRLEN', KEYS[1], field)
            end
        end
        if bytes >= 0 and ARGV[1] == '1' then redis.call('DEL', KEYS[1]) end
        return bytes
        LUA;

    /** @var array<string, true> Collections whose documents hold encrypted values or embed other rows, as keys spell them */
    private array $collections = [];

    /** Whether the same is true of a database's tables, cached as `database_<database>`, and a bucket's files, as `bucket_<bucket>` */
    private bool $tables = false;

    private bool $files = false;

    /** @var list<string> */
    private readonly array $namespaces;

    /**
     * @param list<\Redis> $servers Every server the cache is spread over. Without one, run() fails
     * @param array<string, array<string, array<string, mixed>>> $collections The `collections` config
     * @param list<string> $namespaces What the cache puts in front of its keys, as given to `Cache::withNamespace()`
     */
    public function __construct(
        private readonly array $servers,
        array $collections,
        array $namespaces = [''],
    ) {
        // The cache lowercases a key with its namespace
        $this->namespaces = \array_map(\strtolower(...), $namespaces);

        foreach ($collections as $group => $members) {
            foreach ($members as $id => $collection) {
                // A `subQuery*` filter embeds rows of another collection, and does not say which
                $listed = \array_any(
                    $collection['attributes'] ?? [],
                    fn (Attribute $attribute): bool => \array_any(
                        $attribute->filters,
                        fn (string $filter): bool => $filter === 'encrypt' || \str_starts_with($filter, 'subQuery')
                    )
                );
                if (!$listed) {
                    continue;
                }

                match ($group) {
                    'databases', 'vectorsdb' => $this->tables = true,
                    'buckets' => $this->files = true,
                    default => $this->collections[\strtolower($id)] = true,
                };
            }
        }
    }

    /**
     * @param bool $commit Delete. Without it, only count
     * @param string $pattern DOCUMENTS or LISTS to purge only these, or '' for both
     * @param int $batch Keys asked for per scan
     * @param int $pause Milliseconds to wait after each batch that deleted something
     * @return int How many keys were found or deleted
     * @throws \RuntimeException when a key may be left
     */
    public function run(bool $commit, string $pattern, int $batch, int $pause): int
    {
        if ($this->servers === []) {
            throw new \RuntimeException('No cache server was given to purge, so nothing was deleted. If _APP_CONNECTIONS_CACHE is set, run it once per server, with that empty and the server as _APP_REDIS_HOST.');
        }

        /** @var array<string, array{keys: int, bytes: int}> $counts */
        $counts = [];
        $failed = 0;
        $unknown = 0;
        $stopped = null;

        try {
            foreach ($this->servers as $redis) {
                $cursor = null;
                do {
                    $keys = $redis->scan($cursor, self::KEYS, $batch, 'hash');
                    if ($keys === false) {
                        throw new \RedisException('The scan failed');
                    }

                    $names = [];
                    foreach ($keys as $key) {
                        // Only the records beside entries have a #, which no ID can
                        if (\str_contains($key, '#')) {
                            continue;
                        }

                        $entry = $this->getEntry($key);
                        if ($entry === null) {
                            $unknown += $this->isPrefixed($key) ? 1 : 0;
                            continue;
                        }

                        $name = $this->getName($entry[0], $entry[1], $pattern);
                        if ($name !== null) {
                            $names[$key] = $name;
                        }
                    }

                    $deleted = false;
                    foreach ($this->purge($redis, $names, $commit) as $index => $bytes) {
                        if (!\is_int($bytes)) {
                            $failed++;
                        } elseif ($bytes >= 0) {
                            $name = \array_values($names)[$index];
                            $counts[$name] ??= ['keys' => 0, 'bytes' => 0];
                            $counts[$name]['keys']++;
                            $counts[$name]['bytes'] += $bytes;
                            $deleted = $commit;
                        }
                    }

                    if ($deleted && $pause > 0) {
                        $this->wait($pause);
                    }
                } while ((string) $cursor !== '0');
            }
        } catch (\RedisException $error) {
            $stopped = $error;
        }

        \ksort($counts);
        foreach ($counts as $name => $count) {
            $this->print($name . ': ' . $count['keys'] . ' keys, ' . $count['bytes'] . ' bytes');
        }

        $total = \array_sum(\array_column($counts, 'keys'));
        $summary = ($commit ? 'Deleted ' : 'Found ') . $total . ' cached keys that may hold decrypted values';
        $problems = [
            ...($stopped !== null ? ['The purge stopped before the end of the cache. Run it again.'] : []),
            ...($failed > 0 ? [$failed . ' keys could not be checked or deleted. Run it again.'] : []),
            ...($unknown > 0 ? [$unknown . ' keys look like cached rows behind a prefix that is not known, and were left. Run it again with that prefix as _APP_CACHE_NAMESPACE.'] : []),
        ];
        if ($problems !== []) {
            $this->print($summary . ', not complete');
            throw new \RuntimeException(\implode(' ', $problems), previous: $stopped);
        }
        $this->print($summary);

        return $total;
    }

    protected function print(string $line): void
    {
        Console::log($line);
    }

    protected function wait(int $milliseconds): void
    {
        \usleep($milliseconds * 1000);
    }

    /**
     * @param array<string, string> $names Names by key
     * @return list<mixed> The script's reply per key, false where it failed
     */
    private function purge(\Redis $redis, array $names, bool $commit): array
    {
        if ($names === []) {
            return [];
        }

        $pipeline = $redis->multi(\Redis::PIPELINE);
        foreach (\array_keys($names) as $key) {
            $pipeline->eval(self::PURGE, [$key, $commit ? '1' : '0'], 1);
        }
        $replies = $pipeline->exec();
        if (!\is_array($replies) || \count($replies) !== \count($names)) {
            throw new \RedisException('The server did not reply');
        }

        return $replies;
    }

    /**
     * The parts of a cache entry's key before and after `:collection:`, or null when it is not one under a known namespace.
     *
     * @return array{list<string>, list<string>}|null
     */
    private function getEntry(string $key): ?array
    {
        foreach ($this->namespaces as $namespace) {
            if (!\str_starts_with($key, $namespace)) {
                continue;
            }

            [$scope, $target] = \explode(':collection:', \substr($key, \strlen($namespace)), 2) + [1 => ''];
            $scope = \explode(':', $scope);
            // By the number of parts, as a namespace that is not known can itself end like a cache name
            $listed = \count($scope) === 6 && \str_ends_with($scope[0], '-cache') && $scope[4] === 'database';
            if ($listed || (\count($scope) === 4 && \str_contains($scope[0], '-cache-'))) {
                return [$scope, \explode(':', $target, 2)];
            }
        }

        return null;
    }

    /**
     * Whether a key that is no entry would be one without what is in front of it.
     */
    private function isPrefixed(string $key): bool
    {
        return \array_any(
            \explode(':', \explode(':collection:', $key, 2)[0]),
            fn (string $part): bool => \str_contains($part, '-cache-') || \str_ends_with($part, '-cache')
        );
    }

    /**
     * What an entry is counted as, or null for one to keep. Never an ID, as this is printed.
     *
     * @param list<string> $scope
     * @param list<string> $target
     */
    private function getName(array $scope, array $target, string $pattern): ?string
    {
        if (\count($scope) === 6) {
            // With a second part it is the version of the lists, which a read filling them compares
            return \count($target) === 1 && $target[0] !== '' && $pattern !== self::DOCUMENTS ? 'row lists' : null;
        }

        return ($target[1] ?? '') !== '' && $pattern !== self::LISTS ? $this->getDocumentsName($target[0]) : null;
    }

    private function getDocumentsName(string $collection): ?string
    {
        if (\str_starts_with($collection, 'database_')) {
            // All tables: a key does not tell if its table has, or had, an encrypted column
            if (\str_contains($collection, '_collection_')) {
                return 'rows';
            }

            return $this->tables ? 'tables' : null;
        }

        if (\str_starts_with($collection, 'bucket_')) {
            return $this->files ? 'files' : null;
        }

        return isset($this->collections[$collection]) ? $collection : null;
    }
}
