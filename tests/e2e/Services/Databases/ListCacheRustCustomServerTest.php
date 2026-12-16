<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ApiLegacy;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\SchemaPolling;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Traits\DatabasesUrlHelpers;
use Utopia\Cache\Codec\Igbinary;
use Utopia\Cache\Codec\MessagePack;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

/**
 * The list cache PHP and the Rust API share through Redis: what one caches, the other serves.
 *
 * Each list is read with a `ttl` from one runtime, then from the other, against the same Redis
 * and database. The second read is a hit that answers the same response, without writing a field
 * of its own, so both name the cache key and every field (version, collection, roles, queries)
 * alike. Read again after the hash is removed, the other runtime writes the same fields with the
 * same values, byte for byte.
 *
 * Runs where `_APP_E2E_RUST_ENDPOINT` names the Rust API (the "Users on Rust" job), skipped
 * elsewhere.
 */
final class ListCacheRustCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;
    use ApiLegacy;
    use DatabasesUrlHelpers;
    use SchemaPolling;

    /** The fields the Redis adapter keeps in a hash (its version, and a purge's grace window), not the list cache's. */
    private const array REDIS_FIELDS = ['__utopia_version__', '__utopia_tomb__'];

    private Client $rust;
    private \Redis $redis;

    protected function setUp(): void
    {
        parent::setUp();

        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '') {
            $this->markTestSkipped('_APP_E2E_RUST_ENDPOINT names no Rust API');
        }

        $this->rust = new Client();
        $this->rust->setEndpoint($endpoint);

        $this->redis = new \Redis();
        $this->redis->connect(System::getEnv('_APP_REDIS_HOST', 'redis'), (int) System::getEnv('_APP_REDIS_PORT', '6379'));
        $password = System::getEnv('_APP_REDIS_PASS', '');
        if ($password !== '') {
            $this->redis->auth(\array_filter([System::getEnv('_APP_REDIS_USER', ''), $password]));
        }
    }

    public function testTransactionReadsAfterPhpStagesRowChanges(): void
    {
        $project = $this->getProject();
        $key = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            ...$this->getHeaders(),
        ];
        $owner = $this->session($project['$id'], $this->member($key, []));
        $other = $this->session($project['$id'], $this->member($key, []));

        $database = $this->create($key, '/databases', ['databaseId' => Id::unique(), 'name' => 'Transactions']);
        $table = $this->create($key, $this->getContainerUrl($database), [
            'collectionId' => Id::unique(),
            'name' => 'Books',
            'permissions' => [Permission::read(Role::users()), Permission::write(Role::users())],
        ]);
        foreach ([
            ['string', ['key' => 'title', 'size' => 64]],
            ['integer', ['key' => 'count']],
            ['string', ['key' => 'tags', 'size' => 64, 'array' => true]],
        ] as [$type, $column]) {
            $this->create($key, $this->getSchemaUrl($database, $table, $type), $column + ['required' => true]);
        }
        $this->waitForAllAttributes($database, $table);

        // Bypass the proxy for writes, including PUT, which the proxy routes to Rust.
        $php = (new Client())->setEndpoint('http://appwrite/v1');
        $owner['host'] = $other['host'] = \parse_url($this->endpoint, PHP_URL_HOST);
        $rows = "/tablesdb/{$database}/tables/{$table}/rows";
        $original = ['title' => 'First', 'count' => 1, 'tags' => ['a', 'b']];
        $updated = ['title' => 'Second', 'count' => 2, 'tags' => ['b', 'a', 'b']];
        $upserted = ['title' => 'Third', 'count' => 3, 'tags' => ['c']];
        foreach (['stored', 'removable'] as $rowId) {
            $seed = $php->call(Client::METHOD_POST, $rows, $owner, ['rowId' => $rowId, 'data' => $original]);
            $this->assertSame(201, $seed['headers']['status-code']);
        }

        foreach (['rollback', 'commit'] as $finish) {
            $started = $php->call(Client::METHOD_POST, '/tablesdb/transactions', $owner, ['ttl' => 120]);
            $this->assertSame(201, $started['headers']['status-code']);
            $id = $started['body']['$id'];
            $tx = ['transactionId' => $id];

            // Warm both readers before the first stage, including the empty operation list.
            $warm = $this->assertRowView($php, "{$rows}/stored", $owner, $tx, $original);
            $this->assertRowView($php, "{$rows}/new", $owner, $tx, null);
            $this->assertRowView($php, "{$rows}/stored", $other, $tx, $original);
            $this->assertRowView($php, "{$rows}/removable", $owner, $tx, $original);
            $this->assertRowView($php, "{$rows}/removable", $other, $tx, $original);

            $created = $php->call(Client::METHOD_POST, $rows, $owner, $tx + ['rowId' => 'new', 'data' => $original]);
            $this->assertSame(201, $created['headers']['status-code']);
            $this->assertRowView($php, "{$rows}/new", $owner, $tx, $original);
            $this->assertRowView($php, "{$rows}/new", $other, $tx, null);

            $changed = $php->call(Client::METHOD_PATCH, "{$rows}/stored", $owner, $tx + ['data' => $updated]);
            $this->assertSame(200, $changed['headers']['status-code']);
            $staged = $this->assertRowView($php, "{$rows}/stored", $owner, $tx, $updated);
            $this->assertSame($warm['$updatedAt'], $staged['$updatedAt']);
            $this->assertRowView($php, "{$rows}/stored", $other, $tx, $original);

            $put = $php->call(Client::METHOD_PUT, "{$rows}/stored", $owner, $tx + ['data' => $upserted]);
            $this->assertSame(201, $put['headers']['status-code']);
            $this->assertRowView($php, "{$rows}/stored", $owner, $tx, $upserted);
            $this->assertRowView($php, "{$rows}/stored", $other, $tx, $original);

            foreach (['new' => null, 'removable' => $original] as $rowId => $outside) {
                $path = "{$rows}/{$rowId}";
                $deleted = $php->call(Client::METHOD_DELETE, $path, $owner, $tx);
                $this->assertSame(204, $deleted['headers']['status-code']);
                $this->assertRowView($php, $path, $owner, $tx, null);
                $this->assertRowView($php, $path, $other, $tx, $outside);
            }

            $finished = $php->call(Client::METHOD_PATCH, "/tablesdb/transactions/{$id}", $owner, [$finish => true]);
            $this->assertSame(200, $finished['headers']['status-code']);
            $expected = $finish === 'commit' ? $upserted : $original;
            $this->assertRowView($php, "{$rows}/stored", $owner, $tx, $expected);
            $this->assertRowView($php, "{$rows}/stored", $other, [], $expected);
            $this->assertRowView($php, "{$rows}/new", $owner, [], null);
            $this->assertRowView($php, "{$rows}/removable", $other, [], $finish === 'commit' ? null : $original);
        }
    }

    private function assertRowView(Client $php, string $path, array $headers, array $params, ?array $expected): array
    {
        $reference = $php->call(Client::METHOD_GET, $path, $headers, $params);
        // A refusal must fail the comparison instead of forwarding the request back to PHP.
        $actual = $this->rust->call(Client::METHOD_GET, $path, $headers + ['x-appwrite-fallback' => '1'], $params);
        $this->assertSame($reference['headers']['status-code'], $actual['headers']['status-code'], $path);
        $this->assertSame($expected === null ? 404 : 200, $reference['headers']['status-code'], $path);

        if ($expected === null) {
            $this->assertSame('row_not_found', $reference['body']['type']);
            // Development builds add runtime-specific diagnostics to the public error body.
            foreach (['file', 'line', 'trace'] as $field) {
                unset($reference['body'][$field], $actual['body'][$field]);
            }
        }
        \ksort($reference['body']);
        \ksort($actual['body']);
        $this->assertSame($reference['body'], $actual['body'], $path);
        foreach ($expected ?? [] as $field => $value) {
            $this->assertSame($value, $actual['body'][$field], $field);
        }
        return $actual['body'];
    }

    public function testEachRuntimeServesWhatTheOtherCached(): void
    {
        $project = $this->getProject();
        $key = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        // Two callers whose roles differ and come in different orders: each in two teams, joined
        // in the opposite order, with a label.
        $ada = $this->member($key, ['vip']);
        $bob = $this->member($key, ['vip', 'beta']);
        $first = $this->team($key);
        $second = $this->team($key);
        $this->join($key, $first, $ada['$id']);
        $this->join($key, $second, $ada['$id']);
        $this->join($key, $second, $bob['$id']);
        $this->join($key, $first, $bob['$id']);

        $databaseId = $this->create($key, $this->getApiBasePath(), ['databaseId' => Id::unique(), 'name' => 'Lists/cache ü']);
        $secured = $this->collection($key, $databaseId, true, $first);
        $open = $this->collection($key, $databaseId, false, $first);

        $callers = [
            'key' => $key,
            'guest' => ['content-type' => 'application/json', 'x-appwrite-project' => $project['$id']],
            'ada' => $this->session($project['$id'], $ada),
            'bob' => $this->session($project['$id'], $bob),
        ];

        $lists = [
            'no queries' => [],
            'slash and unicode' => [Query::equal('path', ['a/b', 'naïve 日本 😀'])->toString()],
            'filters, order, limit and offset' => [
                Query::greaterThan('count', -5)->toString(),
                Query::lessThanEqual('ratio', 2.5)->toString(),
                Query::orderDesc('count')->toString(),
                Query::limit(3)->toString(),
                Query::offset(1)->toString(),
            ],
            'select' => [Query::select(['title', 'ratio', '$id'])->toString()],
            'cursor' => [Query::orderAsc('title')->toString(), '{"method":"cursorAfter","values":["d1"]}', Query::limit(2)->toString()],
            'strings and datetimes' => [
                Query::or([Query::startsWith('title', '50%_'), Query::endsWith('title', '/x')])->toString(),
                Query::greaterThan('when', '2020-01-01T00:00:00.000+00:00')->toString(),
            ],
            'empty' => [Query::equal('title', ['nothing matches'])->toString()],
        ];

        foreach ([$secured, $open] as $collectionId) {
            foreach ($callers as $caller => $headers) {
                foreach ($lists as $list => $queries) {
                    foreach ([[$this->client, $this->rust], [$this->rust, $this->client]] as [$writer, $reader]) {
                        $this->crossRead($databaseId, $collectionId, $headers, $queries, $writer, $reader, "{$collectionId} {$caller} {$list}");
                    }
                }
            }
        }

        // `total=false` reads the documents cached with a total: the same field.
        $this->crossRead($databaseId, $secured, $key, [], $this->client, $this->rust, 'no total', '&total=false');
        // TablesDB lists rows through the same cache.
        $this->crossRead($databaseId, $secured, $key, [], $this->rust, $this->client, 'rows', '', true);

        // A permission write purges the collection: its version changes, so what was cached
        // before is read by neither runtime.
        // The rows read above left the same fields (same roles and queries) behind.
        $this->redis->del($this->keyOf($secured) ?? 'none');
        $target = $this->target($databaseId, $secured, [], '');
        $this->assertSame('miss', $this->read($this->client, $target, $key)['headers']['x-appwrite-cache'] ?? null);
        $this->assertSame('hit', $this->read($this->rust, $target, $key)['headers']['x-appwrite-cache'] ?? null);
        $version = $this->version($secured);
        $update = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $secured, 'd1'), $key, [
            'data' => ['title' => 'Dune/1'],
            'permissions' => [Permission::read(Role::any()), Permission::read(Role::team($first))],
        ]);
        $this->assertSame(200, $update['headers']['status-code'], \json_encode($update['body']));
        $this->assertNotSame($version, $this->version($secured));
        $this->assertSame([], $this->fields($secured));
        $this->assertSame('miss', $this->read($this->rust, $target, $key)['headers']['x-appwrite-cache'] ?? null);
        $this->assertSame('hit', $this->read($this->client, $target, $key)['headers']['x-appwrite-cache'] ?? null);
    }

    /**
     * `$writer` reads the list into an empty hash, `$reader` serves it from there, the same; then
     * the other way around.
     */
    private function crossRead(string $databaseId, string $collectionId, array $headers, array $queries, Client $writer, Client $reader, string $case, string $extra = '', bool $rows = false): void
    {
        $case .= $writer === $this->rust ? ' (Rust writes)' : ' (PHP writes)';
        $target = $this->target($databaseId, $collectionId, $queries, $extra, $rows);
        $this->redis->del($this->keyOf($collectionId) ?? 'none');

        $written = $this->read($writer, $target, $headers);
        $this->assertSame(200, $written['headers']['status-code'], $case . ': ' . \json_encode($written['body']));
        $this->assertSame('miss', $written['headers']['x-appwrite-cache'] ?? null, $case);
        $key = $this->keyOf($collectionId);
        $this->assertNotNull($key, $case . ': nothing cached');
        $fields = $this->fields($collectionId);
        $empty = $written['body'][$rows ? 'rows' : 'documents'] === [];
        $types = \array_map(fn (string $field): string => \substr($field, \strrpos($field, ':') + 1), \array_keys($fields));
        $this->assertSame(match (true) {
            $empty => ['total'],
            \str_contains($extra, 'total=false') => ['documents', 'operations'],
            default => ['documents', 'operations', 'total'],
        }, $types, $case);

        $served = $this->read($reader, $target, $headers);
        $this->assertSame(200, $served['headers']['status-code'], $case . ': ' . \json_encode($served['body']));
        $this->assertSame($empty ? 'miss' : 'hit', $served['headers']['x-appwrite-cache'] ?? null, $case);
        $this->assertSame($written['body'], $served['body'], $case);
        // Served from what the writer cached: the reader looked up the same fields, total included.
        $this->assertSame($fields, $this->fields($collectionId), $case);

        // Cached by the reader into an empty hash: the same key, fields and values.
        $this->redis->del($key);
        $again = $this->read($reader, $target, $headers);
        $this->assertSame('miss', $again['headers']['x-appwrite-cache'] ?? null, $case);
        $this->assertSame($written['body'], $again['body'], $case);
        $this->assertSame($key, $this->keyOf($collectionId), $case);
        $this->assertSame($fields, $this->fields($collectionId), $case);
    }

    private function target(string $databaseId, string $collectionId, array $queries, string $extra, bool $rows = false): string
    {
        $path = $rows
            ? "/tablesdb/{$databaseId}/tables/{$collectionId}/rows"
            : $this->getRecordUrl($databaseId, $collectionId);
        $query = \implode('&', \array_map(fn (string $q): string => 'queries[]=' . \rawurlencode($q), $queries));

        return $path . '?ttl=600' . ($query === '' ? '' : '&' . $query) . $extra;
    }

    private function read(Client $client, string $target, array $headers): array
    {
        if ($client === $this->rust) {
            // The Rust API is reached by its own address, for the domain PHP is reached by.
            $headers['host'] = \parse_url($this->endpoint, PHP_URL_HOST);
        }

        return $client->call(Client::METHOD_GET, $target, $headers);
    }

    /** The collection's cache key: the hash of its cached lists. */
    private function keyOf(string $collectionId): ?string
    {
        $keys = \array_values(\array_filter(
            $this->redis->keys('*:collection:' . $collectionId) ?: [],
            fn (string $key): bool => !\str_ends_with($key, ':version'),
        ));
        $this->assertLessThanOrEqual(1, \count($keys), \json_encode($keys));

        return $keys[0] ?? null;
    }

    /** The collection's version as the list cache stored it, empty before its first purge. */
    private function version(string $collectionId): string
    {
        $versions = $this->redis->keys('*:collection:' . $collectionId . ':version') ?: [];
        $this->assertLessThanOrEqual(1, \count($versions));

        return $versions === [] ? '' : (string) $this->redis->hGet($versions[0], $versions[0]);
    }

    /**
     * The hash's fields and the bytes each stores after its envelope's timestamp: the cached value
     * as the codec wrote it.
     *
     * @return array<string, string>
     */
    private function fields(string $collectionId): array
    {
        $key = $this->keyOf($collectionId);
        $fields = $key === null ? [] : ($this->redis->hGetAll($key) ?: []);
        $fields = \array_diff_key($fields, \array_flip(self::REDIS_FIELDS));
        \ksort($fields);

        // ['time' => <int>, 'data' => <value>] as `_APP_CACHE_CODEC` writes it: the value follows the `data` key.
        [$codec, $data] = System::getEnv('_APP_CACHE_CODEC', 'igbinary') === 'msgpack'
            ? [new MessagePack(), "\xa4data"]
            : [new Igbinary(), "\x11\x04data"];
        return \array_map(function (string $stored) use ($codec, $data): string {
            $this->assertIsArray($codec->decode($stored));
            if ($codec instanceof MessagePack) {
                $deflated = (\ord($stored[3]) & MessagePack::DEFLATED) !== 0;
                $stored = \substr($stored, 4);
                $stored = $deflated ? (string) \gzuncompress($stored) : $stored;
            }
            $at = \strpos($stored, $data);
            $this->assertNotFalse($at, 'not an envelope: ' . \bin2hex($stored));

            return \bin2hex(\substr($stored, $at + \strlen($data)));
        }, $fields);
    }

    private function create(array $headers, string $path, array $params): string
    {
        $created = $this->client->call(Client::METHOD_POST, $path, $headers, $params);
        $this->assertContains($created['headers']['status-code'], [201, 202], $path . ': ' . \json_encode($created['body']));

        return $created['body']['$id'] ?? $created['body']['key'];
    }

    private function collection(array $headers, string $databaseId, bool $documentSecurity, string $team): string
    {
        $collectionId = $this->create($headers, $this->getContainerUrl($databaseId), [
            'collectionId' => Id::unique(),
            'name' => 'Böoks/' . ($documentSecurity ? 'secured' : 'open'),
            'documentSecurity' => $documentSecurity,
            'permissions' => [Permission::read(Role::any()), Permission::read(Role::label('vip')), Permission::create(Role::users())],
        ]);

        $attributes = [
            ['string', ['key' => 'title', 'size' => 255, 'required' => true]],
            ['string', ['key' => 'path', 'size' => 2048, 'required' => false, 'default' => 'a/b\\c "q" ü']],
            ['string', ['key' => 'nom', 'size' => 64, 'required' => false, 'array' => true]],
            ['integer', ['key' => 'count', 'required' => false, 'min' => -1000, 'max' => 9007199254740993, 'default' => 0]],
            ['float', ['key' => 'ratio', 'required' => false, 'min' => -1.5, 'max' => 1e10, 'default' => 2.0]],
            ['boolean', ['key' => 'done', 'required' => false, 'default' => false]],
            ['datetime', ['key' => 'when', 'required' => false]],
            ['enum', ['key' => 'kind', 'elements' => ['a/b', 'ü', '日本'], 'required' => false]],
        ];
        foreach ($attributes as [$type, $params]) {
            $this->create($headers, $this->getSchemaUrl($databaseId, $collectionId, $type), $params);
        }
        foreach ($attributes as [, $params]) {
            $this->waitForAttribute($databaseId, $collectionId, $params['key']);
        }
        $this->create($headers, $this->getIndexUrl($databaseId, $collectionId), ['key' => 'title_idx', 'type' => 'key', 'attributes' => ['title']]);
        $this->create($headers, $this->getIndexUrl($databaseId, $collectionId), ['key' => 'mixed', 'type' => 'key', 'attributes' => ['title', 'count'], 'orders' => ['ASC', 'DESC'], 'lengths' => [128, null]]);
        $this->waitForIndex($databaseId, $collectionId, 'title_idx');
        $this->waitForIndex($databaseId, $collectionId, 'mixed');

        $documents = [
            ['d1', ['title' => 'Dune/1', 'path' => 'a/b', 'nom' => ['naïve', '日本', '😀'], 'count' => 9007199254740993, 'ratio' => 0.1, 'done' => true, 'when' => '2024-02-01T00:00:00.000+00:00', 'kind' => 'a/b'], [Permission::read(Role::any())]],
            ['d2', ['title' => '50%_off', 'path' => 'naïve 日本 😀', 'nom' => [], 'count' => -1, 'ratio' => -1.0E-7, 'kind' => 'ü'], [Permission::read(Role::team($team))]],
            ['d3', ['title' => 'a/x', 'count' => 3, 'ratio' => 2.0, 'when' => '2030-01-01T05:00:00.000+05:00'], [Permission::read(Role::label('beta'))]],
            ['d4', ['title' => 'Emma', 'count' => 4, 'ratio' => 1.5], [Permission::read(Role::users())]],
            ['d5', ['title' => 'Zed "quoted" \\ back', 'count' => 5], []],
        ];
        foreach ($documents as [$documentId, $data, $permissions]) {
            $this->create($headers, $this->getRecordUrl($databaseId, $collectionId), [
                'documentId' => $documentId,
                'data' => $data,
                'permissions' => $permissions,
            ]);
        }

        return $collectionId;
    }

    private function member(array $headers, array $labels): array
    {
        $email = \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';
        $userId = $this->create($headers, '/users', ['userId' => Id::unique(), 'email' => $email, 'password' => 'password', 'name' => 'Lister']);
        $updated = $this->client->call(Client::METHOD_PUT, "/users/{$userId}/labels", $headers, ['labels' => $labels]);
        $this->assertSame(200, $updated['headers']['status-code']);

        return ['$id' => $userId, 'email' => $email];
    }

    private function team(array $headers): string
    {
        return $this->create($headers, '/teams', ['teamId' => Id::unique(), 'name' => 'Readers']);
    }

    private function join(array $headers, string $teamId, string $userId): void
    {
        $this->create($headers, "/teams/{$teamId}/memberships", ['userId' => $userId, 'roles' => ['owner']]);
    }

    private function session(string $projectId, array $user): array
    {
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], ['email' => $user['email'], 'password' => 'password']);
        $this->assertSame(201, $session['headers']['status-code'], \json_encode($session['body']));

        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ];
    }
}
