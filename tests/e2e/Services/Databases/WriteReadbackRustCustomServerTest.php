<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\OpenSSL\OpenSSL;
use PDO;
use PHPUnit\Framework\AssertionFailedError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\MariaDB;
use Utopia\Database\Adapter\MySQL;
use Utopia\Database\Database;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\System\System;

#[Group('mysqlWriteReadback')]
final class WriteReadbackRustCustomServerTest extends Scope
{
    use ConcurrentRowWrites;
    use ProjectCustom;
    use SideServer;

    private array $headers;

    public static function apis(): array
    {
        $cases = [];
        foreach ([true, false] as $security) {
            $mode = $security ? 'on' : 'off';
            $cases["documents, security $mode"] = ['databases', 'collections', 'documents', 'document', $security];
            $cases["rows, security $mode"] = ['tablesdb', 'tables', 'rows', 'row', $security];
        }
        return $cases;
    }

    private function writer(): PDO
    {
        $host = System::getEnv('_APP_DB_HOST');
        $port = System::getEnv('_APP_DB_PORT', '3306');
        $schema = System::getEnv('_APP_DB_SCHEMA', 'appwrite');
        return new PDO("mysql:host=$host;port=$port;dbname=$schema;charset=utf8mb4", System::getEnv('_APP_DB_USER'), System::getEnv('_APP_DB_PASS'), [
            PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
            PDO::ATTR_EMULATE_PREPARES => false,
            PDO::ATTR_DEFAULT_FETCH_MODE => PDO::FETCH_ASSOC,
        ]);
    }

    /**
     * The platform database over the writer, to read project key rows.
     */
    private function platform(): Database
    {
        $adapter = System::getEnv('_APP_DB_ADAPTER') === 'mysql' ? new MySQL($this->writer()) : new MariaDB($this->writer());
        return (new Database($adapter, new Cache(new None())))
            ->setDatabase(System::getEnv('_APP_DB_SCHEMA', 'appwrite'))
            ->setNamespace('_console')
            ->setAuthorization(new Authorization());
    }

    private function sequence(PDO $db, string $table, string $id): int
    {
        $query = $db->prepare("SELECT _id FROM $table WHERE _uid = ?");
        $query->execute([$id]);
        $sequence = $query->fetchColumn();
        $this->assertIsInt($sequence, $table);
        return $sequence;
    }

    private function fixture(Client $php, string $api, string $containers, string $items, string $kind, bool $security): array
    {
        $id = Id::unique();
        $database = $php->call('POST', "/$api", $this->headers, ['databaseId' => $id, 'name' => 'Readback']);
        $this->assertSame(201, $database['headers']['status-code'], $database['body']['message'] ?? '');
        $legacy = $api === 'databases';
        $path = "/$api/$id/$containers";
        $table = $php->call('POST', $path, $this->headers, [
            $legacy ? 'collectionId' : 'tableId' => 'records',
            'name' => 'Records',
            $kind . 'Security' => $security,
            $legacy ? 'attributes' : 'columns' => [
                ['key' => 'serialNumber', 'type' => 'integer'],
                ['key' => 'label', 'type' => 'varchar', 'size' => 8],
                ['key' => 'wideLabel', 'type' => 'varchar', 'size' => 14000],
                ['key' => 'summary', 'type' => 'text'],
                ['key' => 'article', 'type' => 'mediumtext'],
                ['key' => 'count32', 'type' => 'integer', 'min' => -2147483648, 'max' => 2147483647],
                ['key' => 'bounded', 'type' => 'integer', 'min' => -10, 'max' => 10],
                ['key' => 'wide', 'type' => 'bigint'],
                ['key' => 'amount', 'type' => 'double'],
                ['key' => 'rounded', 'type' => 'double'],
                ['key' => 'fraction', 'type' => 'datetime', 'filters' => ['datetime']],
                ['key' => 'instant', 'type' => 'datetime', 'filters' => ['datetime']],
                ['key' => 'location', 'type' => 'point'],
                ['key' => 'secret', 'type' => 'string', 'size' => 512, 'filters' => ['encrypt']],
            ],
            'indexes' => [['key' => 'serialIndex', 'type' => 'unique', 'attributes' => ['serialNumber']]],
        ]);
        $this->assertSame(201, $table['headers']['status-code'], $table['body']['message'] ?? '');

        $sql = $this->writer();
        $project = $this->sequence($sql, '_console_projects', $this->headers['x-appwrite-project']);
        $database = $this->sequence($sql, "_{$project}_databases", $id);
        $prefix = "_{$project}_database_$database";
        $collection = $this->sequence($sql, $prefix, 'records');
        $name = "{$prefix}_collection_$collection";
        // Keep the normal DOUBLE and DATETIME(3) too. Force the engine to handle
        // ties that schema validation and millisecond conversion otherwise hide.
        $sql->exec("ALTER TABLE $name MODIFY rounded DECIMAL(8,2), MODIFY fraction DATETIME(2)");
        return ["$path/records/$items", $name, $project, $database, $collection];
    }

    private function clients(): array
    {
        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '' || !in_array(System::getEnv('_APP_DB_ADAPTER'), ['mysql', 'mariadb'], true)) {
            $this->markTestSkipped('Requires the Rust API and a MySQL or MariaDB writer');
        }

        $this->headers = [
            'host' => parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            ...$this->getHeaders(),
        ];
        $php = (new Client())->setEndpoint('http://appwrite/v1');
        $rust = (new Client())->setEndpoint($endpoint);
        return [$php, $rust];
    }

    public static function bulkActions(): \Iterator
    {
        yield 'delete' => ['bulkDelete'];
        yield 'update' => ['bulkUpdate'];
    }

    #[DataProvider('bulkActions')]
    public function testBulkCommitRechecksTheLockedRow(string $action): void
    {
        [$php, $rust] = $this->clients();
        [$path, $table] = $this->fixture($php, 'tablesdb', 'tables', 'rows', 'row', true);
        $database = explode('/', $path)[2];
        $created = $php->call('POST', $path, $this->headers, ['rowId' => 'target', 'data' => ['label' => 'before']]);
        $this->assertSame(201, $created['headers']['status-code']);
        $started = $php->call('POST', '/tablesdb/transactions', $this->headers, ['ttl' => 120]);
        $this->assertSame(201, $started['headers']['status-code']);
        $transaction = '/tablesdb/transactions/' . $started['body']['$id'];
        $base = ['databaseId' => $database, 'tableId' => 'records'];
        $data = ['queries' => [Query::equal('$id', ['target'])->toString()]];
        if ($action === 'bulkUpdate') {
            $data['data'] = ['label' => 'edited'];
        }
        $staged = $php->call('POST', "$transaction/operations", $this->headers, [
            'operations' => [
                $base + ['action' => 'bulkCreate', 'data' => [['$id' => 'earlier', 'label' => 'staged']]],
                $base + ['action' => $action, 'data' => $data],
            ],
        ]);
        $this->assertSame(201, $staged['headers']['status-code']);

        // Commit the competing write only once Rust is waiting for the same row.
        $db = $this->writer();
        $waiting = $db->prepare("SELECT COUNT(*) FROM information_schema.PROCESSLIST
            WHERE ID <> CONNECTION_ID() AND LOCATE(?, INFO) > 0 AND INFO LIKE '%FOR UPDATE%'");
        // A secondary-index lock can also block the earlier insert on MariaDB.
        // Lock just the target's primary key so replay reaches the delete recheck.
        $sequence = $this->sequence($db, $table, 'target');
        $db->beginTransaction();
        try {
            $this->assertSame($sequence, $db->query("SELECT _id FROM $table WHERE _id = $sequence FOR UPDATE")->fetchColumn());
            $deadline = microtime(true) + 10;
            $request = ['PATCH', $transaction, $this->headers + ['x-appwrite-fallback' => '1'], ['commit' => true], $rust->getEndpoint()];
            [$response] = $this->client->callConcurrently([$request], followRedirects: false, onProgress: function () use ($db, $waiting, $table, $sequence, $deadline): void {
                if (!$db->inTransaction()) {
                    return;
                }
                $waiting->execute([$table]);
                if ($waiting->fetchColumn() > 0) {
                    $this->assertSame(1, $db->exec("UPDATE $table SET label = 'newer', _updatedAt = UTC_TIMESTAMP(3) WHERE _id = $sequence"));
                    $db->commit();
                } elseif (microtime(true) >= $deadline) {
                    $this->fail('The commit did not lock the bulk write target');
                }
            });
            $this->assertFalse($db->inTransaction());
        } finally {
            if ($db->inTransaction()) {
                $db->rollBack();
            }
        }
        $this->assertSame(409, $response['headers']['status-code']);
        $this->assertSame('transaction_conflict', $response['body']['type']);
        $failed = $php->call('GET', $transaction, $this->headers);
        $this->assertSame('failed', $failed['body']['status']);
        $this->assertSame(['target' => 'newer'], $db->query("SELECT _uid, label FROM $table")->fetchAll(PDO::FETCH_KEY_PAIR));
    }

    #[DataProvider('apis')]
    public function testSingleWriteReadback(string $api, string $containers, string $items, string $kind, bool $security): void
    {
        [$php, $rust] = $this->clients();
        [$left, $a] = $this->fixture($php, $api, $containers, $items, $kind, $security);
        [$right, $b] = $this->fixture($php, $api, $containers, $items, $kind, $security);
        $initial = ['read("any")'];
        $changed = ['update("users")'];
        $secrets = [];
        $labels = [];
        foreach ([
            ['POST', 'first', 'created', $initial, 201],
            ['PATCH', 'first', 'patched', $changed, 200],
            ['PUT', 'first', 'replaced', $initial, 200],
            ['PUT', 'second', 'inserted', $initial, 200],
            ['DELETE', 'first', null, $initial, 204],
        ] as [$method, $id, $label, $permissions, $status]) {
            $suffix = "/$id";
            $body = [];
            if ($label === null) {
                unset($secrets[$id], $labels[$id]);
            } else {
                $labels[$id] = $label;
                $data = ['label' => $label];
                if (!isset($secrets[$id])) {
                    $secrets[$id] = 'seed';
                    $data += ['secret' => $secrets[$id], 'wide' => 9007199254740993, 'amount' => 1.25];
                }
                $body = ['data' => $data, 'permissions' => $permissions];
                if ($method === 'POST') {
                    $suffix = '';
                    $body[$kind . 'Id'] = $id;
                }
            }
            foreach ([[$php, $left, $a, []], [$rust, $right, $b, ['x-appwrite-fallback' => '1']]] as [$client, $path, $table, $extra]) {
                $url = $path . $suffix;
                $send = fn () => $client->call($method, $url, $this->headers + $extra, $body);
                $this->failMidWrite($table, $id, $label, $send);
                $result = $send();
                $this->assertSame($status, $result['headers']['status-code'], "$method $url " . ($result['body']['message'] ?? ''));
                $stored = $this->raw($table);
                if ($method === 'DELETE') {
                    $this->assertSame(404, $send()['headers']['status-code']);
                    $this->assertSame($stored, $this->raw($table));
                }
                $rows = $stored[0];
                $this->assertSame($labels, array_column($rows, 'label', '_uid'));
                foreach ($rows as $row) {
                    $this->assertSame([9007199254740993, 1.25], [$row['wide'], $row['amount']]);
                }
            }
            $this->compare($a, $b, $secrets, $permissions);
            if ($method === 'PATCH') {
                foreach ([[], $changed] as $grants) {
                    foreach ([[$php, $left], [$rust, $right]] as [$client, $path]) {
                        $result = $client->call('PATCH', $path . $suffix, $this->headers, ['permissions' => $grants]);
                        $this->assertSame(200, $result['headers']['status-code']);
                        $this->assertSame($grants, $result['body']['$permissions']);
                    }
                    $this->compare($a, $b, $secrets, $grants);
                }
            }
        }
    }

    private function failMidWrite(string $table, string $id, ?string $label, callable $send): void
    {
        $db = $this->writer();
        $before = $this->raw($table);
        $event = $label === null ? 'DELETE' : 'INSERT';
        $marker = $table . '_probe';
        // MEMORY is deliberately outside the rollback. Record what the transaction
        // saw after the first statement so an early rejection cannot pass this test.
        $db->exec("CREATE TABLE $marker (seen VARCHAR(8)) ENGINE=MEMORY");
        try {
            $db->exec("CREATE TRIGGER $marker AFTER $event ON {$table}_perms FOR EACH ROW
                BEGIN
                    INSERT INTO $marker VALUES ((SELECT label FROM $table WHERE _uid = " . $db->quote($id) . "));
                    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'readback interruption';
                END");
            ob_start();
            try {
                $response = $send();
            } finally {
                ob_end_clean();
            }
            $this->assertSame(500, $response['headers']['status-code']);
            $this->assertSame([$label], $db->query("SELECT seen FROM $marker")->fetchAll(PDO::FETCH_COLUMN));
            $this->assertSame($before, $this->raw($table));
        } finally {
            $db->exec("DROP TRIGGER IF EXISTS $marker");
            $db->exec("DROP TABLE $marker");
        }
    }

    #[Group('relationshipReadback')]
    #[DataProvider('apis')]
    public function testRelationshipReadback(string $api, string $containers, string $items, string $kind, bool $security): void
    {
        [$php, $rust] = $this->clients();
        $tables = [];
        foreach ([$php, $rust] as $client) {
            [$path, $table, $project, $database] = $this->fixture($php, $api, $containers, $items, $kind, $security);
            $tables[] = $table;
            $base = dirname($path, 2);
            $legacy = $api === 'databases';
            $created = $php->call('POST', $base, $this->headers, [
                $legacy ? 'collectionId' : 'tableId' => 'tags',
                'name' => 'Tags',
                $legacy ? 'attributes' : 'columns' => [['key' => 'title', 'type' => 'varchar', 'size' => 16]],
            ]);
            $this->assertSame(201, $created['headers']['status-code']);
            $schema = "$base/records/" . ($legacy ? 'attributes' : 'columns');
            $relationship = $php->call('POST', "$schema/relationship", $this->headers, [
                $legacy ? 'relatedCollectionId' : 'relatedTableId' => 'tags',
                'type' => 'manyToMany', 'key' => 'tags', 'twoWay' => true, 'twoWayKey' => 'links',
            ]);
            $this->assertSame(202, $relationship['headers']['status-code']);
            $this->assertEventually(function () use ($php, $schema): void {
                $read = $php->call('GET', "$schema/tags", $this->headers);
                $this->assertSame('available', $read['body']['status'] ?? null);
            }, 60000, 250);
            $seed = $php->call('POST', $path, $this->headers, [
                $kind . 'Id' => 'linked',
                'data' => ['label' => 'before', 'tags' => [['$id' => 'blue', 'title' => 'Blue']]],
            ]);
            $this->assertSame(201, $seed['headers']['status-code'], $seed['body']['message'] ?? '');

            $db = $this->writer();
            $prefix = "_{$project}_database_$database";
            $related = $prefix . '_collection_' . $this->sequence($db, $prefix, 'tags');
            $metadata = "_{$project}__metadata";
            $parent = $this->sequence($db, $metadata, substr($table, strlen("_{$project}_")));
            $child = $this->sequence($db, $metadata, substr($related, strlen("_{$project}_")));
            $junction = "_{$project}__{$parent}_$child";
            $before = [$this->raw($related), $this->raw($junction)];
            $this->assertCount(1, $before[0][0]);
            $this->assertCount(1, $before[1][0]);
            $headers = $this->headers + ($client === $rust ? ['x-appwrite-fallback' => '1'] : []);
            $created = $client->call('POST', $path, $headers, [$kind . 'Id' => 'plain', 'data' => ['label' => 'other']]);
            $this->assertSame(201, $created['headers']['status-code']);
            $this->assertSame($before, [$this->raw($related), $this->raw($junction)]);
            $updated = $client->call('PATCH', "$path/linked", $headers, ['data' => ['label' => 'after']]);
            $this->assertSame(200, $updated['headers']['status-code']);
            $this->assertSame(['after', 'other'], array_column($this->raw($table)[0], 'label'));
            $this->assertSame($before, [$this->raw($related), $this->raw($junction)]);

            if ($client === $rust) {
                $records = $this->raw($table);
                foreach ([
                    ['POST', $path, [$kind . 'Id' => 'new', 'data' => ['tags' => ['blue']]], 'relationshipWrite'],
                    ['PATCH', "$path/linked", ['data' => ['tags' => []]], 'relationshipWrite'],
                    ['DELETE', "$path/linked", ['project' => $headers['x-appwrite-project']], 'relationshipWrite'],
                    ['PUT', "$path/linked", ['data' => ['tags' => ['blue']]], 'relationshipWrite'],
                    ['PUT', "$path/new", ['data' => ['tags' => ['blue']]], 'relationshipWrite'],
                ] as [$method, $url, $body, $reason]) {
                    $refused = $rust->call($method, $url, $headers, $body);
                    $this->assertSame($reason, $refused['headers']['x-appwrite-unported-reason'] ?? null, $method);
                    $this->assertSame($records, $this->raw($table));
                    $this->assertSame($before, [$this->raw($related), $this->raw($junction)]);
                }
            }
        }
        $this->compare($tables[0], $tables[1], ['linked' => null, 'plain' => null], []);
    }

    private function phpCount(Client $php, string $url, int $expected): void
    {
        $read = $php->call('GET', $url, $this->headers);
        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertSame($expected, $read['body']['count32']);
    }

    private function arithmeticCases(string $kind, int $sign): array
    {
        $bound = $sign === 1 ? 'max' : 'min';
        $limit = $kind === 'document' ? 'attribute_limit_exceeded' : 'column_limit_exceeded';
        return [
            'exact' => ['count32', 10, ['value' => 2, $bound => 10 + 2 * $sign], 10 + 2 * $sign],
            'column' => ['bounded', 10 * $sign, ['value' => 1], $limit],
            'past' => ['count32', 10, ['value' => 1, $bound => 10], $limit],
            'big' => ['wide', 9007199254740993, ['value' => 2], 9007199254740993 + 2 * $sign],
            'float' => ['amount', 1.25, ['value' => 0.125], 1.25 + 0.125 * $sign],
            'null' => ['count32', null, ['value' => 3], 3 * $sign],
            'negative' => ['count32', 10, ['value' => -1], 'general_argument_invalid'],
            'round' => ['count32', 10, ['value' => 1.5], 10 + 2 * $sign],
            'noop' => ['count32', 10, ['value' => 0.25], 10],
            'race' => ['count32', 10, ['value' => 1], 10 + 2 * $sign],
        ];
    }

    private function changeNumber(Client $client, string $url, array $headers, array $body, string $name, string $id, string $column, int|float|string $expected, bool $race): array
    {
        $request = ['PATCH', $url, $headers, $body, $client->getEndpoint()];
        $results = $race
            ? $this->race($this->writer(), $name, $id, [$request, $request])
            : [$client->call('PATCH', $url, $headers, $body)];
        $this->assertCount($race ? 2 : 1, $results);
        $values = [];
        foreach ($results as $result) {
            $this->assertSame(is_string($expected) ? 400 : 200, $result['headers']['status-code'], "$url " . ($result['body']['message'] ?? ''));
            if (is_string($expected)) {
                $this->assertSame($expected, $result['body']['type'], $url);
            } else {
                $values[] = $result['body'][$column];
            }
        }
        sort($values);
        return $values;
    }

    #[Group('arithmeticReadback')]
    public function testArithmeticErrors(): void
    {
        [$php, $rust] = $this->clients();
        $project = $this->headers['x-appwrite-project'];
        $session = $this->getUser();
        $readKey = $this->getNewKey(['documents.read', 'rows.read']);
        $public = $this->headers;
        unset($public['x-appwrite-key']);
        $callers = [
            'guest' => $public,
            'session' => $public + ['cookie' => "a_session_$project=" . $session['session']],
            'key' => $this->headers,
        ];

        foreach (self::apis() as [$api, $containers, $items, $kind, $security]) {
            if (!$security) {
                continue;
            }
            [$base, $table] = $this->fixture($php, $api, $containers, $items, $kind, true);
            foreach (['visible' => ['read("any")'], 'hidden' => []] as $id => $permissions) {
                $seed = $php->call('POST', $base, $this->headers, [
                    $kind . 'Id' => $id,
                    'data' => ['count32' => 7],
                    'permissions' => $permissions,
                ]);
                $this->assertSame(201, $seed['headers']['status-code']);
            }
            // Test for FAILURE. An unreadable record is hidden, a readable one can still refuse updates.
            $before = $this->raw($table);
            $missing = str_replace('/records/', '/missing/', $base);
            foreach ($callers as $caller => $headers) {
                $cases = [
                    "$base/missing/count32" => $kind . '_not_found',
                    "$base/visible/missing" => $kind === 'document' ? 'attribute_not_found' : 'column_not_found',
                    "$missing/visible/count32" => $kind === 'document' ? 'collection_not_found' : 'table_not_found',
                    "$base/visible/count32" => $caller === 'key' ? 'general_unauthorized_scope' : 'user_unauthorized',
                ];
                if ($caller !== 'key') {
                    $cases["$base/hidden/count32"] = $kind . '_not_found';
                }
                foreach (['increment', 'decrement'] as $action) {
                    foreach ($cases as $path => $type) {
                        $url = "$path/$action";
                        $auth = $type === 'general_unauthorized_scope' ? $public + ['x-appwrite-key' => $readKey] : $headers;
                        $expected = $php->call('PATCH', $url, $auth, ['value' => 1]);
                        $this->assertSame($before, $this->raw($table));
                        $actual = $rust->call('PATCH', $url, $auth + ['x-appwrite-fallback' => '1'], ['value' => 1]);
                        $this->assertSame($before, $this->raw($table));
                        $label = "$caller $url";
                        $this->assertSame(str_ends_with($type, '_not_found') ? 404 : 401, $expected['headers']['status-code'], $label);
                        $this->assertSame($type, $expected['body']['type'], $label);
                        $this->assertArrayNotHasKey('x-appwrite-unported-reason', $actual['headers']);
                        // The second request consumes the next hit in the same window, except for keys.
                        if (isset($expected['headers']['x-ratelimit-remaining'])) {
                            $reset = $expected['headers']['x-ratelimit-reset'];
                            if ($actual['headers']['x-ratelimit-reset'] !== $reset) {
                                $expected['headers']['x-ratelimit-reset'] = (string) ((int) $reset + 60);
                                $expected['headers']['x-ratelimit-remaining'] = (string) ((int) $expected['headers']['x-ratelimit-limit'] - 1);
                            } elseif ($caller !== 'key' && System::getEnv('_APP_OPTIONS_ABUSE') === 'enabled') {
                                $expected['headers']['x-ratelimit-remaining'] = (string) ((int) $expected['headers']['x-ratelimit-remaining'] - 1);
                            }
                        }
                        // Development mode adds the runtime's own source locations.
                        if (isset($expected['body']['trace'])) {
                            unset($expected['headers']['content-length'], $actual['headers']['content-length']);
                        }
                        foreach (['file', 'line', 'trace'] as $debug) {
                            unset($expected['body'][$debug], $actual['body'][$debug]);
                        }
                        foreach (['date', 'x-debug-speed', 'connection'] as $transport) {
                            unset($expected['headers'][$transport], $actual['headers'][$transport]);
                        }
                        ksort($expected['body']);
                        ksort($actual['body']);
                        ksort($expected['headers']);
                        ksort($actual['headers']);
                        $this->assertSame($expected['body'], $actual['body'], $label);
                        $this->assertSame($expected['headers'], $actual['headers'], $label);
                    }
                }
            }
        }
    }

    #[Group('arithmeticReadback')]
    public function testCommittedArithmetic(): void
    {
        [$php, $rust] = $this->clients();
        $receipts = [];
        foreach (self::apis() as [$api, $containers, $items, $kind, $security]) {
            [$left, $a] = $this->fixture($php, $api, $containers, $items, $kind, $security);
            [$right, $b, $project, $database, $table] = $this->fixture($php, $api, $containers, $items, $kind, $security);
            $permissions = ['read("any")', 'update("users")'];
            $secrets = [];
            foreach (['increment' => 1, 'decrement' => -1] as $change => $sign) {
                $operation = $change . ($kind === 'document' ? 'DocumentAttribute' : 'RowColumn');
                // Each case has a distinct sequence, including failures and rounded no-ops.
                foreach ($this->arithmeticCases($kind, $sign) as $case => [$column, $start, $body, $expected]) {
                    $id = $change . $case;
                    $secrets[$id] = 'unchanged';
                    $data = [$column => $start, 'secret' => $secrets[$id], 'serialNumber' => count($secrets)] + $this->values(0);
                    foreach ([$left, $right] as $path) {
                        $seed = $php->call('POST', $path, $this->headers, [$kind . 'Id' => $id, 'data' => $data, 'permissions' => $permissions]);
                        $this->assertSame(201, $seed['headers']['status-code'], $seed['body']['message'] ?? '');
                    }

                    $answers = [];
                    foreach ([[$php, $left, $a, []], [$rust, $right, $b, ['x-appwrite-fallback' => '1']]] as [$client, $path, $name, $extra]) {
                        $url = "$path/$id/$column/$change";
                        $headers = $this->headers + $extra;
                        $before = $this->raw($name);
                        $index = array_search($id, array_column($before[0], '_uid'), true);
                        $this->assertIsInt($index);
                        $this->assertSame($start, $before[0][$index][$column], $url);
                        $checkCache = $client === $rust && $case === 'exact';
                        if ($checkCache) {
                            $this->phpCount($php, "$path/$id", $start);
                        }
                        $values = $this->changeNumber($client, $url, $headers, $body, $name, $id, $column, $expected, $case === 'race');
                        if ($checkCache) {
                            $this->phpCount($php, "$path/$id", $expected);
                        }
                        $answers[] = $values;
                        $after = $this->raw($name);
                        if (!is_string($expected) && $expected !== $start) {
                            $before[0][$index][$column] = $expected;
                            $this->assertGreaterThan($before[0][$index]['_updatedAt'], $after[0][$index]['_updatedAt'], $url);
                            $before[0][$index]['_updatedAt'] = $after[0][$index]['_updatedAt'];
                            if ($client === $rust) {
                                $row = $after[0][$index]['_id'];
                                foreach ($values as $_) {
                                    $receipts[] = "$operation $project $database $table $row";
                                }
                            }
                        }
                        $this->assertSame($before, $after, "$url changed unexpected stored bytes or permission rows");
                    }
                    $this->assertSame($answers[0], $answers[1], $id);
                    $this->compare($a, $b, $secrets, $permissions);
                }
            }
        }
        $this->assertNotEmpty($receipts);
        $this->assertNotFalse(file_put_contents('/tmp/arithmetic-receipts', implode("\n", $receipts) . "\n"));
    }

    #[DataProvider('apis')]
    public function testCommittedWrites(string $api, string $containers, string $items, string $kind, bool $security): void
    {
        [$php, $rust] = $this->clients();
        [$left, $a] = $this->fixture($php, $api, $containers, $items, $kind, $security);
        [$right, $b] = $this->fixture($php, $api, $containers, $items, $kind, $security);

        // The loop marker prevents the Rust server from forwarding a decline to PHP.
        $write = function (string $method, string $suffix, array $body, int $status) use ($php, $rust, $left, $right): void {
            foreach ([[$php, $left, []], [$rust, $right, ['x-appwrite-fallback' => '1']]] as [$client, $path, $extra]) {
                $result = $client->call($method, $path . $suffix, $this->headers + $extra, $body);
                $this->assertSame($status, $result['headers']['status-code'], "$method $path$suffix " . ($result['body']['message'] ?? ''));
            }
        };

        $initial = ['read("any")', 'update("users")'];
        $changed = ['read("users")', 'delete("users")'];
        $secrets = $this->checkLargeWrites($a, $b, $kind, $write, $initial, $changed);
        for ($i = 0; $i < 100; $i++) {
            $id = "r$i";
            $data = ['serialNumber' => $i] + $this->values($i);
            if ($i !== 0) {
                $data['secret'] = match ($i) {
                    1 => null,
                    2 => '',
                    default => "before\0🙂$i",
                };
            }
            $secrets[$id] = $data['secret'] ?? null;
            $write('POST', '', [$kind . 'Id' => $id, 'data' => $data, 'permissions' => $initial], 201);
        }
        $this->compare($a, $b, $secrets, $initial);

        $this->checkUnpaddedSecret($a, $b, $write, $secrets['r10']);

        $before = [$this->raw($a), $this->raw($b)];
        foreach ([
            ['label' => '123456789'],
            ['label' => str_repeat('🙂', 9)],
            ['count32' => -2147483648],
            ['count32' => 2147483648],
            ['instant' => 'not-a-date'],
            ['location' => [0, 0, 0]],
        ] as $i => $invalid) {
            $write('POST', '', [$kind . 'Id' => "invalid$i", 'data' => $invalid, 'permissions' => $changed], 400);
            $write('PATCH', '/r3', ['data' => $invalid, 'permissions' => $changed], 400);
        }
        // The unique index rejects both operations after validation.
        $duplicate = ['data' => ['serialNumber' => 1], 'permissions' => $changed];
        $write('POST', '', [$kind . 'Id' => 'duplicate'] + $duplicate, 409);
        $write('PATCH', '/r3', $duplicate, 409);
        $this->assertSame($before, [$this->raw($a), $this->raw($b)], 'Rejected writes changed the database');

        foreach (array_keys($secrets) as $id) {
            $write('PATCH', "/$id", ['data' => $this->values((int) substr($id, 1) + 1), 'permissions' => $changed], 200);
        }
        $this->compare($a, $b, $secrets, $changed);
        $this->checkCorruption($a, $b, $secrets, $changed);

        foreach (array_keys($secrets) as $id) {
            $secrets[$id] = "after\0é$id";
            $write('PATCH', "/$id", ['data' => ['secret' => $secrets[$id]], 'permissions' => []], 200);
        }
        $this->compare($a, $b, $secrets, []);
    }

    private function checkLargeWrites(string $a, string $b, string $kind, callable $write, array $initial, array $changed): array
    {
        $sizes = ['r100' => 262143, 'r101' => 262145];
        $secrets = [];
        $expected = [];
        foreach ($sizes as $id => $bytes) {
            $secrets[$id] = "protected-$id";
            $data = ['label' => 'before', 'secret' => $secrets[$id], 'article' => ''];
            $body = [$kind . 'Id' => $id, 'data' => $data, 'permissions' => $initial];
            // Client::call uses json_encode. ASCII padding fixes the entire POST size.
            $padding = $bytes - strlen(json_encode($body, JSON_THROW_ON_ERROR));
            $body['data']['article'] = str_repeat('a', $padding - 1) . 'Z';
            $this->assertSame($bytes, strlen(json_encode($body, JSON_THROW_ON_ERROR)));
            $write('POST', '', $body, 201);
            $expected[$id] = ['before', $body['data']['article'], null, null];
        }
        $this->compare($a, $b, $secrets, $initial, $expected);

        foreach (array_keys($sizes) as $id) {
            $write('PATCH', "/$id", ['data' => ['label' => 'after'], 'permissions' => $changed], 200);
            $expected[$id][0] = 'after';
        }
        $this->compare($a, $b, $secrets, $changed, $expected);

        // Here the stored UTF-8 bytes straddle 256 KiB. Fill VARCHAR in characters
        // and TEXT in bytes, leaving room in the SQL row for the other columns.
        $wideLabel = str_repeat('🙂', 14000);
        $summary = str_repeat('🙂', 16383) . '終';
        $this->assertSame(65535, strlen($summary));
        foreach ($sizes as $id => $bytes) {
            $article = str_repeat('🙂', intdiv($bytes, 4)) . str_repeat('z', $bytes % 4);
            $this->assertSame($bytes, strlen($article));
            $data = ['article' => $article, 'wideLabel' => $wideLabel, 'summary' => $summary];
            $write('PATCH', "/$id", ['data' => $data, 'permissions' => $initial], 200);
            $expected[$id] = ['after', $article, $wideLabel, $summary];
        }
        $this->compare($a, $b, $secrets, $initial, $expected);
        return $secrets;
    }

    private function checkUnpaddedSecret(string $a, string $b, callable $write, string $expected): void
    {
        $sql = $this->writer();
        foreach ([$a, $b] as $table) {
            $value = $sql->query("SELECT secret FROM $table WHERE _uid = 'r10'")->fetchColumn();
            $box = json_decode($value, true, flags: JSON_THROW_ON_ERROR);
            $this->assertStringEndsWith('=', $box['data']);
            $box['data'] = rtrim($box['data'], '=');
            $unpadded = json_encode($box, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
            $update = $sql->prepare("UPDATE $table SET secret = ? WHERE _uid = 'r10'");
            $update->execute([$unpadded]);
            $stored = $sql->query("SELECT secret FROM $table WHERE _uid = 'r10'")->fetchColumn();
            $this->assertSame($unpadded, $stored);
            $matches = $expected === $this->plaintext($stored, $table, 'r10');
            $this->assertTrue($matches, "$table/r10 unpadded fixture");
        }

        // PHP can re-encrypt with a fresh IV and padding. Compare authenticated
        // plaintext even when the PATCH response cannot decode the old value.
        $write('PATCH', '/r10', ['data' => ['label' => 'changed']], 200);
        $db = $this->writer();
        foreach ([$a, $b] as $table) {
            $row = $db->query("SELECT label, secret FROM $table WHERE _uid = 'r10'")->fetch();
            $this->assertSame('changed', $row['label']);
            $matches = $expected === $this->plaintext($row['secret'], $table, 'r10');
            $this->assertTrue($matches, "$table/r10 plaintext changed");
        }
    }

    private function checkCorruption(string $a, string $b, array $secrets, array $changed): void
    {
        // A committed loss of an untouched encrypted field must trip the same check.
        $sql = $this->writer();
        $original = $sql->query("SELECT secret FROM $b WHERE _uid = 'r3'")->fetchColumn();
        $this->assertSame(1, $sql->exec("UPDATE $b SET secret = NULL WHERE _uid = 'r3'"));
        try {
            $this->compare($a, $b, $secrets, $changed);
        } catch (AssertionFailedError $failure) {
            $this->assertStringContainsString("$b/r3 secret", $failure->getMessage());
            return;
        } finally {
            $sql->prepare("UPDATE $b SET secret = ? WHERE _uid = 'r3'")->execute([$original]);
        }
        $this->fail('Undetected corruption');
    }

    /** @phpstan-impure */
    private function raw(string $table): array
    {
        $db = $this->writer();
        $rows = $db->prepare("SELECT * FROM $table ORDER BY _id");
        $rows->execute();
        return [
            $rows->fetchAll(),
            $db->query("SELECT * FROM {$table}_perms ORDER BY _id")->fetchAll(),
        ];
    }

    private function values(int $i): array
    {
        return [
            'label' => str_repeat($i % 3 === 0 ? 'a' : '🙂', 7 + $i % 2),
            'count32' => [-2147483647, 2147483647, 0][$i % 3],
            'wide' => [PHP_INT_MIN, PHP_INT_MAX, 9007199254740991, 9007199254740992, 9007199254740993, -9007199254740993][$i % 6],
            'rounded' => [1.125, -1.125, 1.124, -1.126][$i % 4],
            'fraction' => ['2024-02-29T23:59:59.999Z', '2020-01-01T00:00:00.125Z', '2020-01-01T00:00:00.124Z'][$i % 3],
            'amount' => [0.125, -0.125, 1.005, -1.005, 0.0000001][$i % 5],
            'instant' => ['2024-02-29T23:59:59.999999Z', '2020-01-01T00:00:00.123499+05:30', '2020-01-01T00:00:00.123500-07:00'][$i % 3],
            'location' => [[-180, -90], [180, 90], [0.125, -0.125], [0, 0]][$i % 4],
        ];
    }

    /**
     * @param string $table the row's table, `_{projectInternalId}_{collection}`, which a project-key value is bound to
     * @param string $id the row's `$id`, which a project-key value is bound to as well
     */
    private function plaintext(?string $value, string $table, string $id): ?string
    {
        // PHP stores an empty value as it is, unencrypted
        if ($value === null || $value === '') {
            return $value;
        }
        $box = json_decode($value, true, flags: JSON_THROW_ON_ERROR);
        // PHP writes with the project's key; the Rust API still writes with the server key
        if (array_key_exists('key', $box)) {
            [$project, $collection] = explode('_', substr($table, 1), 2);
            return (new Cipher(new Keys($this->platform(), new Env())))->decrypt($box, $project, $collection, 'secret', $id);
        }
        $this->assertSame(OpenSSL::CIPHER_AES_128_GCM, $box['method']);
        $plain = OpenSSL::decrypt($box['data'], $box['method'], EncryptionKey::get((string) $box['version']), 0, hex2bin($box['iv']), hex2bin($box['tag']));
        $this->assertIsString($plain);
        return $plain;
    }

    private function compare(string $a, string $b, array $secrets, array $permissions, array $large = []): void
    {
        $db = $this->writer();
        $expected = [];
        foreach (array_keys($secrets) as $id) {
            foreach ($permissions as $permission) {
                $parsed = Permission::parse($permission);
                $expected[] = [$id, $parsed->getPermission(), $parsed->getRole()];
            }
        }
        sort($expected);
        sort($permissions);
        $snapshots = [];
        foreach ([$a, $b] as $table) {
            $perms = $db->query("SELECT _document, _type, _permission FROM {$table}_perms")->fetchAll(PDO::FETCH_NUM);
            sort($perms);
            $this->assertSame($expected, $perms, $table);
            // Native prepared results preserve binary64 precision. Exclude only the
            // generated sequence and wall clock values from cross-server equality.
            $query = $db->prepare("SELECT _uid, _permissions, serialNumber, HEX(label) AS label,
                count32, bounded, wide, amount, rounded, fraction, instant, ST_SRID(location) AS srid,
                HEX(ST_AsBinary(location)) AS pointBytes, secret, article, wideLabel, summary FROM $table ORDER BY _uid");
            $query->execute();
            $rows = $query->fetchAll();
            $this->assertCount(count($secrets), $rows);
            foreach ($rows as $index => $row) {
                $id = $row['_uid'];
                $this->assertArrayHasKey($id, $secrets);
                if (isset($large[$id])) {
                    $actual = [hex2bin($row['label']), $row['article'], $row['wideLabel'], $row['summary']];
                    $matches = $large[$id] === $actual;
                    $this->assertTrue($matches, "$table/$id large column bytes");
                }
                // Keep plaintext out of assertion diffs, including the negative control.
                $matches = $secrets[$id] === $this->plaintext($row['secret'], $table, $id);
                $this->assertTrue($matches, "$table/$id secret");
                unset($rows[$index]['secret']);
                $stored = json_decode($row['_permissions'], true, flags: JSON_THROW_ON_ERROR);
                sort($stored);
                $this->assertSame($permissions, $stored);
                unset($rows[$index]['_permissions']);
            }
            $snapshots[] = $rows;
        }
        $this->assertSame($snapshots[0], $snapshots[1]);
    }
}
