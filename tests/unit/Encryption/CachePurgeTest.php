<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Encryption\CachePurge;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Redis as RedisCache;
use Utopia\Cache\Cache;
use Utopia\Database\Attribute;
use Utopia\System\System;

/**
 * Against the stack's Redis, in a database of its own, as a scan sees every key of one.
 */
final class CachePurgeTest extends TestCase
{
    private const int DATABASE = 13;

    /** The ones a deployment has: a database of its own, tables shared by tenants, a dedicated server */
    private const array SCOPES = [
        'default-cache-db:appwrite:_1:',
        'default-cache-db:appwrite:_1:42',
        'default-cache-dedicated.example.com:default::',
        'named-cache-dedicated.example.com:default::',
    ];

    private const string MARKER = 'secret-value';

    private \Redis $redis;

    protected function setUp(): void
    {
        $this->redis = $this->connect();
        $this->redis->flushDB();
    }

    protected function tearDown(): void
    {
        $this->redis->flushDB();
    }

    public function testDeletesOnlyKeysThatMayHoldEncryptedValues(): void
    {
        $kept = $this->seedKept();
        foreach (['', 'v2:'] as $namespace) {
            foreach ($this->purged($namespace) as $key) {
                $this->seed($key);
            }
        }
        $total = \count($this->purged('')) * 2;

        $this->assertSame($total, $this->purge()[0]);

        foreach (['', 'v2:'] as $namespace) {
            foreach ($this->purged($namespace) as $key) {
                $this->assertSame(0, $this->redis->exists($key), $key);
            }
        }
        $this->assertSame($kept, $this->snapshot());
        $this->assertSame(0, $this->purge()[0], 'A second run found keys');
    }

    public function testADryRunDeletesNothingAndNamesNoIdOrValue(): void
    {
        foreach ($this->purged('v2:') as $key) {
            $this->seed($key);
        }
        $this->seedKept();
        $before = $this->snapshot();

        [$found, $output] = $this->purge(commit: false);

        $this->assertSame(\count($this->purged('v2:')), $found);
        $this->assertSame($before, $this->snapshot());
        $this->assertStringContainsString('users: 4 keys', $output);
        foreach ([self::MARKER, 'some-id', '_1', '42', 'example.com'] as $private) {
            $this->assertStringNotContainsString($private, $output);
        }
    }

    /**
     * @param list<string> $left
     */
    #[DataProvider('patterns')]
    public function testAPatternLimitsWhatIsDeleted(string $pattern, array $left): void
    {
        $this->seed('default-cache-db:appwrite:_1::collection:users:some-id');
        $this->seed('default-cache:db:_1::database:7:collection:some-id');

        $this->assertSame(1, $this->purge(pattern: $pattern)[0]);

        $this->assertSame($left, $this->redis->keys('*'));
    }

    /**
     * @return \Iterator<string, array{string, list<string>}>
     */
    public static function patterns(): \Iterator
    {
        yield 'documents' => [CachePurge::DOCUMENTS, ['default-cache:db:_1::database:7:collection:some-id']];
        yield 'lists' => [CachePurge::LISTS, ['default-cache-db:appwrite:_1::collection:users:some-id']];
    }

    public function testANewEncryptedAttributeIsCovered(): void
    {
        $keys = [
            'default-cache-db:appwrite:_1::collection:plain:some-id',
            'default-cache-db:appwrite:_1::collection:bucket_3:some-id',
            'default-cache-db:appwrite:_1::collection:database_7:some-id',
        ];
        foreach ($keys as $key) {
            $this->seed($key);
        }
        $config = ['console' => ['plain' => $this->collection()], 'buckets' => ['files' => $this->collection()], 'databases' => ['collections' => $this->collection()]];
        $this->assertSame(0, $this->purge(collections: $config)[0]);

        $encrypted = $this->collection('encrypt');
        $config = ['console' => ['plain' => $encrypted], 'buckets' => ['files' => $encrypted], 'databases' => ['collections' => $encrypted]];

        $this->assertSame(3, $this->purge(collections: $config)[0]);
        $this->assertSame([], $this->redis->keys('*'));
    }

    public function testAReadFillingADocumentCannotSaveWhatItReadBeforeThePurge(): void
    {
        $cache = new Cache(new RedisCache($this->redis));
        $key = 'default-cache-db:appwrite:_1::collection:users:some-id';
        $cache->save($key, ['name' => 'cached'], 'field');
        $lease = $cache->getLease($key);

        $this->assertSame(1, $this->purge()[0]);

        $this->assertFalse($cache->saveWithLease($key, ['name' => 'read before the purge'], 'field', $lease));
        $this->assertFalse($cache->load($key, 60, 'field'));
        $this->assertNotFalse($cache->saveWithLease($key, ['name' => 'read after it'], 'field', $cache->getLease($key)));
    }

    public function testTheMarkerOfAWriteStays(): void
    {
        $cache = new Cache((new RedisCache($this->redis))->setLeaseGraceWindow(60000));
        $key = 'default-cache-db:appwrite:_1::collection:users:some-id';
        $cache->purge($key);
        $before = $this->snapshot();
        $this->assertNotSame([], $before);

        $this->assertSame(0, $this->purge()[0]);

        $this->assertSame($before, $this->snapshot());
    }

    public function testKeysBehindAnUnknownPrefixFailThePurge(): void
    {
        $known = 'default-cache-db:appwrite:_1::collection:users:some-id';
        $unknown = [];
        foreach (['other:', 'other-cache:', 'other-cache-blue:'] as $prefix) {
            $unknown[] = $prefix . $known;
            $unknown[] = $prefix . 'default-cache:db:_1::database:7:collection:some-id';
        }
        foreach ([$known, ...$unknown] as $key) {
            $this->seed($key);
        }

        foreach ([false, true] as $commit) {
            try {
                $this->purge(commit: $commit);
                $this->fail('A purge that left keys it could not read succeeded');
            } catch (\RuntimeException $error) {
                $this->assertStringContainsString('6 keys look like cached rows behind a prefix that is not known', $error->getMessage());
                $this->assertStringNotContainsString('other', $error->getMessage());
            }
        }
        $this->assertSame(0, $this->redis->exists($known));
        $this->assertSame(6, $this->redis->exists(...$unknown));

        $this->assertSame(6, $this->purge(namespaces: ['', 'other:', 'other-cache:', 'other-cache-blue:'])[0]);
        $this->assertSame([], $this->redis->keys('*'));
    }

    #[DataProvider('namespaces')]
    public function testDeletesWhatTheCacheWroteUnderItsNamespace(string $namespace): void
    {
        $cache = new Cache(new RedisCache($this->redis))->withNamespace($namespace);
        $cache->save('default-cache-db:appwrite:_1::collection:users:some-id', ['name' => 'cached'], 'field');

        $this->assertSame(1, $this->purge(namespaces: ['', $namespace])[0]);

        $this->assertSame([], $this->redis->keys('*'));
    }

    /**
     * @return \Iterator<string, array{string}>
     */
    public static function namespaces(): \Iterator
    {
        yield 'none' => [''];
        yield 'with a separator' => ['v2:'];
        yield 'without one' => ['v2'];
        yield 'with capitals' => ['Blue:Green:'];
    }

    public function testAPurgeWithoutAServerFails(): void
    {
        $this->expectException(\RuntimeException::class);

        $this->purge(servers: []);
    }

    public function testAPurgeThatStopsHalfwayFailsAndCanBeRunAgain(): void
    {
        $this->seed('default-cache-db:appwrite:_1::collection:users:some-id');
        $broken = new class () extends \Redis {
            #[\Override]
            public function scan(null|int|string &$iterator, ?string $pattern = null, int $count = 0, ?string $type = null): array|false
            {
                throw new \RedisException('Connection lost');
            }
        };

        try {
            $this->purge(servers: [$this->redis, $broken]);
            $this->fail('A purge that did not reach the end succeeded');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('Run it again', $error->getMessage());
        }

        $this->seed('default-cache-db:appwrite:_1::collection:users:other-id');
        $this->assertSame(1, $this->purge()[0]);
    }

    public function testAKeyThatCannotBeDeletedFailsThePurge(): void
    {
        $key = 'default-cache-db:appwrite:_1::collection:users:some-id';
        $this->seed($key);
        $user = 'cache-purge-test';
        $this->redis->acl('SETUSER', $user, 'on', '>password', '~*', '+@all', '-del');
        $denied = $this->connect();
        $denied->auth([$user, 'password']);
        $denied->select(self::DATABASE);

        try {
            $this->purge(servers: [$denied]);
            $this->fail('A purge that left a key succeeded');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('1 keys could not be checked or deleted. Run it again', $error->getMessage());
        } finally {
            $this->redis->acl('DELUSER', $user);
        }

        $this->assertSame(1, $this->redis->exists($key));
        $this->assertSame(1, $this->purge()[0]);
    }

    /**
     * @return list<string>
     */
    private function purged(string $namespace): array
    {
        $keys = [
            $namespace . 'default-cache:db:_1::database:7:collection:some-id',
            $namespace . 'default-cache:db:_1:42:database:7:collection:some-id',
            // A table may have this ID
            $namespace . 'default-cache::_1::database:7:collection:version',
        ];
        foreach (self::SCOPES as $scope) {
            foreach (['users', 'sessions', 'teams', 'rules', 'database_7', 'database_7_collection_9'] as $collection) {
                $keys[] = $namespace . $scope . ':collection:' . $collection . ':some-id';
            }
        }

        return $keys;
    }

    /**
     * One of every other kind of key the cache's server holds.
     *
     * @return array<string, array{string, int}>
     */
    private function seedKept(): array
    {
        foreach (['', 'v2:'] as $namespace) {
            foreach (self::SCOPES as $scope) {
                foreach ([
                    'plain:some-id', // a collection without encrypted values
                    'unknown:some-id',
                    'bucket_3:some-id',
                    '_metadata:users',
                    '_metadata:database_7_collection_9',
                    'users#state',
                    'users:query#epoch',
                    'users:query#0a1b:2:some-hash',
                    'plain', // the lists of presences
                ] as $target) {
                    $this->seed($namespace . $scope . ':collection:' . $target);
                }
                $this->seed($namespace . $scope . ':project:some-id:functions:events');
            }
            $this->seed($namespace . 'default-cache:db:_1::database:7:collection:some-id:version', ttl: 86400);
            $this->seed($namespace . 'default-cache:db:_1:42:database:7:collection:some-id:version', ttl: 86400);
        }

        foreach ([
            'default:qcache:users:some-hash',
            'jobs-event-1-some-id',
            'redelivery:functions:some-hash',
            'pwned-passwords:some-hash:abcde',
            'oidc-jwks-pem:some-hash',
            'smtp-breaker:some-key',
            '12345678', // an installation of a Git provider
            'origin-some-id',
        ] as $key) {
            $this->seed($key, ttl: 3600);
        }
        // A rate limit, whose key can hold a URL that reads like an entry
        $this->redis->setex('abuse__x-cache-db:url:/:collection:users:some-id__1', 3600, '7');

        return $this->snapshot();
    }

    private function seed(string $key, ?int $ttl = null): void
    {
        $this->redis->hMSet($key, ['some-field' => self::MARKER, '__utopia_version__' => 'some-version']);
        if ($ttl !== null) {
            $this->redis->expire($key, $ttl);
        }
    }

    /**
     * @return array<string, array{string, int}> The bytes and the time each key expires at
     */
    private function snapshot(): array
    {
        $snapshot = [];
        foreach ($this->redis->keys('*') as $key) {
            $snapshot[$key] = [(string) $this->redis->dump($key), (int) $this->redis->expiretime($key)];
        }
        \ksort($snapshot);

        return $snapshot;
    }

    /**
     * @param list<\Redis>|null $servers
     * @param array<string, array<string, array<string, mixed>>>|null $collections
     * @param list<string> $namespaces
     * @return array{int, string} How many keys it reports, and its output
     */
    private function purge(bool $commit = true, string $pattern = '', ?array $servers = null, ?array $collections = null, array $namespaces = ['', 'v2:']): array
    {
        $collections ??= [
            'console' => ['teams' => $this->collection('subQueryOrganizationKeys'), 'rules' => $this->collection('subQueryRuleRecords'), 'plain' => $this->collection('json')],
            'projects' => ['users' => $this->collection('encrypt'), 'sessions' => $this->collection('json', 'encrypt')],
            'databases' => ['collections' => $this->collection('subQueryAttributes')],
            'buckets' => ['files' => $this->collection('json')],
        ];

        $purge = new class ($servers ?? [$this->redis], $collections, $namespaces) extends CachePurge {
            public string $output = '';

            #[\Override]
            protected function print(string $line): void
            {
                $this->output .= $line . "\n";
            }
        };

        return [$purge->run($commit, $pattern, 10, 0), $purge->output];
    }

    /**
     * @return array<string, mixed>
     */
    private function collection(string ...$filters): array
    {
        return ['attributes' => [
            Attribute::string(key: 'name', size: 255),
            Attribute::string(key: 'value', size: 255, filters: \array_values($filters)),
        ]];
    }

    private function connect(): \Redis
    {
        $redis = new \Redis();
        $redis->connect(System::getEnv('_APP_REDIS_HOST', 'redis'), (int) System::getEnv('_APP_REDIS_PORT', '6379'));

        $password = System::getEnv('_APP_REDIS_PASS', '');
        if ($password !== '') {
            $redis->auth(\array_values(\array_filter([System::getEnv('_APP_REDIS_USER', ''), $password])));
        }
        $redis->select(self::DATABASE);

        return $redis;
    }
}
