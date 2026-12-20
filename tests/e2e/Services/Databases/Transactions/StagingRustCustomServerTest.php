<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases\Transactions;

use PDO;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\Databases\ConcurrentRowWrites;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

final class StagingRustCustomServerTest extends Scope
{
    use ConcurrentRowWrites;
    use ProjectCustom;
    use SideServer;

    /** @return array{PDO, string, string} */
    private function transactionTables(string $projectId): array
    {
        $host = System::getEnv('_APP_DB_HOST');
        $postgres = System::getEnv('_APP_DB_ADAPTER') === 'postgresql';
        $driver = $postgres ? 'pgsql' : 'mysql';
        $port = System::getEnv('_APP_DB_PORT', $postgres ? '5432' : '3306');
        $schema = System::getEnv('_APP_DB_SCHEMA', 'appwrite');
        $db = new PDO("{$driver}:host=$host;port=$port;dbname=$schema", System::getEnv('_APP_DB_USER'), System::getEnv('_APP_DB_PASS'), [
            PDO::ATTR_EMULATE_PREPARES => false,
        ]);
        // PostgreSQL uses the configured database name as its schema too.
        $prefix = $postgres ? '"' . str_replace('"', '""', $schema) . '".' : '';
        $project = $db->prepare("SELECT _id FROM {$prefix}_console_projects WHERE _uid = ?");
        $project->execute([$projectId]);
        $sequence = $project->fetchColumn();
        $this->assertIsInt($sequence);
        $table = "{$prefix}_{$sequence}_transactions";
        $logs = "_{$sequence}_transactionLogs";
        if ($postgres) {
            $logs = $prefix . '"' . $logs . '"';
        }
        return [$db, $table, $logs];
    }

    public static function surfaces(): \Iterator
    {
        yield 'documents' => ['databases', 'legacy', 'collections', 'collectionId', 'documents', 'documentId', 'attributes'];
        yield 'rows' => ['tablesdb', 'tablesdb', 'tables', 'tableId', 'rows', 'rowId', 'columns'];
    }

    #[DataProvider('surfaces')]
    public function testPhpFinishesTransactionsCreatedByRust(string $api, string $type, string $containers, string $containerId, string $items, string $itemId, string $fields): void
    {
        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '' || !in_array(System::getEnv('_APP_DB_ADAPTER'), ['mariadb', 'mysql', 'postgresql'], true)) {
            $this->markTestSkipped('Requires the Rust API and a PostgreSQL, MySQL or MariaDB writer');
        }

        $rust = (new Client())->setEndpoint($endpoint);
        $php = (new Client())->setEndpoint('http://appwrite/v1');
        $project = $this->getProject()['$id'];
        $headers = [
            'host' => parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $project,
        ];
        $key = $headers + $this->getHeaders();
        $owner = $headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        $other = $headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        [$db, $table, $logs] = $this->transactionTables($project);
        $database = Id::unique();
        $created = $php->call('POST', "/$api", $key, ['databaseId' => $database, 'name' => 'Transactions']);
        $this->assertSame(201, $created['headers']['status-code']);
        $path = "/$api/$database/$containers";
        $collection = $php->call('POST', $path, $key, [
            $containerId => 'records',
            'name' => 'Records',
            'permissions' => [Permission::create(Role::users()), Permission::read(Role::users())],
            $fields => [['key' => 'label', 'type' => 'varchar', 'size' => 16]],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);

        $base = "/$api/transactions";
        $operation = static fn (string $id, string $label): array => [
            'action' => 'create',
            'databaseId' => $database,
            $containerId => 'records',
            $itemId => $id,
            'data' => ['label' => $label],
        ];
        $lookup = $db->prepare("SELECT _id, type, status, operations FROM $table WHERE _uid = ?");
        $assertStored = function (string $id, string $status, int $count) use ($lookup, $type): int {
            $lookup->execute([$id]);
            $row = $lookup->fetch(PDO::FETCH_NUM);
            $this->assertIsArray($row);
            [$sequence, $family, $state, $operations] = $row;
            $this->assertSame([$type, $status, $count], [$family, $state, $operations]);
            return $sequence;
        };
        $postgres = $db->getAttribute(PDO::ATTR_DRIVER_NAME) === 'pgsql';
        $entries = $db->prepare($postgres
            ? "SELECT \"documentId\" FROM $logs WHERE \"transactionInternalId\" = ? ORDER BY _id"
            : "SELECT documentId FROM $logs WHERE transactionInternalId = ? ORDER BY _id");
        foreach ([$owner, $key] as $caller) {
            foreach (['rollback' => 'rolled_back', 'commit' => 'committed'] as $action => $status) {
                // Test for SUCCESS. Call Rust directly with the loop marker so it cannot delegate the POST.
                $create = $rust->call('POST', $base, $caller + ['x-appwrite-fallback' => '1'], ['ttl' => 900]);
                $this->assertSame(201, $create['headers']['status-code']);
                $transaction = $create['body'];
                $this->assertSame('pending', $transaction['status']);
                $this->assertSame(0, $transaction['operations']);
                $this->assertEqualsWithDelta(900, strtotime($transaction['expiresAt']) - strtotime($transaction['$createdAt']), 1);
                $id = $transaction['$id'];
                $url = "$base/$id";
                $read = $php->call('GET', $url, $caller);
                $this->assertSame(200, $read['headers']['status-code']);
                $this->assertSame($transaction, $read['body']);
                if ($caller === $owner) {
                    $this->assertSame($transaction, $php->call('GET', $url, $key)['body']);
                }
                $sequence = $assertStored($id, 'pending', 0);

                // Test for FAILURE. Another session cannot see or finish the transaction.
                foreach (['GET' => [], 'PATCH' => ['commit' => true]] as $method => $body) {
                    $hidden = $php->call($method, $url, $other, $body);
                    $this->assertSame(404, $hidden['headers']['status-code']);
                    $this->assertSame('transaction_not_found', $hidden['body']['type']);
                }

                // Both writers append to the same transaction. Check each prefix before PHP finishes it.
                $records = [];
                foreach (['php' => $php, 'rust' => $rust] as $label => $writer) {
                    $record = Id::unique();
                    $records[$label] = $record;
                    $headersForWriter = $writer === $rust ? $caller + ['x-appwrite-fallback' => '1'] : $caller;
                    $stage = $writer->call('POST', "$url/operations", $headersForWriter, [
                        'operations' => [$operation($record, $label)],
                    ], followRedirects: false);
                    $this->assertSame(201, $stage['headers']['status-code']);
                    $this->assertSame(count($records), $stage['body']['operations']);
                    $this->assertSame($sequence, $assertStored($id, 'pending', count($records)));
                    $this->assertSame($transaction['expiresAt'], $stage['body']['expiresAt']);
                    $entries->execute([$sequence]);
                    $this->assertSame(array_values($records), $entries->fetchAll(PDO::FETCH_COLUMN));
                    $this->assertSame(404, $php->call('GET', "$path/records/$items/$record", $key)['headers']['status-code']);
                }

                $finish = $php->call('PATCH', $url, $caller, [$action => true]);
                $this->assertSame(200, $finish['headers']['status-code'], $finish['body']['message'] ?? '');
                $this->assertSame($status, $finish['body']['status']);
                $this->assertSame($sequence, $assertStored($id, $status, count($records)));
                foreach ($records as $label => $record) {
                    $result = $php->call('GET', "$path/records/$items/$record", $key);
                    $this->assertSame($action === 'commit' ? 200 : 404, $result['headers']['status-code']);
                    if ($action === 'commit') {
                        $this->assertSame($record, $result['body']['$id']);
                        $this->assertSame($label, $result['body']['label']);
                    }
                }
                $this->assertEventually(function () use ($entries, $sequence): void {
                    $entries->execute([$sequence]);
                    $this->assertSame([], $entries->fetchAll(PDO::FETCH_COLUMN));
                }, 30_000);
                $this->assertSame($status, $php->call('GET', $url, $caller)['body']['status']);
            }
        }

        // Test for FAILURE. Expire a fresh transaction before PHP first reads it.
        $create = $rust->call('POST', $base, $key + ['x-appwrite-fallback' => '1']);
        $this->assertSame(201, $create['headers']['status-code']);
        $this->assertEqualsWithDelta(300, strtotime($create['body']['expiresAt']) - strtotime($create['body']['$createdAt']), 1);
        $id = $create['body']['$id'];
        $expiry = $postgres ? '"expiresAt"' : 'expiresAt';
        $db->prepare("UPDATE $table SET $expiry = '2000-01-01 00:00:00' WHERE _uid = ?")->execute([$id]);
        $sequence = $assertStored($id, 'pending', 0);
        $batch = ['operations' => [$operation(Id::unique(), 'expired')]];
        foreach ([
            [$rust, 'POST', "$base/$id/operations", $batch],
            [$php, 'POST', "$base/$id/operations", $batch],
            [$php, 'PATCH', "$base/$id", ['commit' => true]],
        ] as [$client, $method, $url, $body]) {
            $requestHeaders = $client === $rust ? $key + ['x-appwrite-fallback' => '1'] : $key;
            $expired = $client->call($method, $url, $requestHeaders, $body, followRedirects: false);
            $this->assertSame(410, $expired['headers']['status-code']);
            $this->assertSame('transaction_expired', $expired['body']['type']);
            $this->assertSame($sequence, $assertStored($id, 'pending', 0));
            $entries->execute([$sequence]);
            $this->assertSame([], $entries->fetchAll(PDO::FETCH_COLUMN));
        }

        // Two callers each commit one PHP create and one Rust create. Rollbacks contribute no writes.
        $usage = $headers + ['x-appwrite-key' => $this->getNewKey(['usage.read'])];
        $this->assertEventually(function () use ($php, $usage, $database): void {
            $response = $php->call('GET', '/usage/events', $usage, [
                'metrics' => ['databases.operations.writes'],
                'queries' => [Query::equal('resourceId', [$database])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(4, (int) array_sum(array_column($response['body']['metrics'][0]['points'], 'value')));
        }, 60_000, 500);
    }

    #[DataProvider('surfaces')]
    public function testPhpCommitsSingleWritesStagedByRust(string $api, string $type, string $containers, string $containerId, string $items, string $itemId, string $fields): void
    {
        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '') {
            $this->markTestSkipped('Requires the Rust API');
        }

        $rust = (new Client())->setEndpoint($endpoint);
        $php = (new Client())->setEndpoint('http://appwrite/v1');
        $key = [
            'host' => parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            ...$this->getHeaders(),
        ];
        // The loop marker keeps Rust from handing a staged write to PHP.
        $direct = $key + ['x-appwrite-fallback' => '1'];
        $database = Id::unique();
        $created = $php->call('POST', "/$api", $key, ['databaseId' => $database, 'name' => 'Staged writes']);
        $this->assertSame(201, $created['headers']['status-code']);
        $collection = $php->call('POST', "/$api/$database/$containers", $key, [
            $containerId => 'records',
            'name' => 'Records',
            $fields => [['key' => 'label', 'type' => 'varchar', 'size' => 16]],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $path = "/$api/$database/$containers/records/$items";
        foreach (['kept', 'gone'] as $id) {
            $seed = $php->call('POST', $path, $key, [$itemId => $id, 'data' => ['label' => $id]]);
            $this->assertSame(201, $seed['headers']['status-code']);
        }
        $transaction = $php->call('POST', "/$api/transactions", $key);
        $this->assertSame(201, $transaction['headers']['status-code']);
        $id = $transaction['body']['$id'];
        $staged = ['transactionId' => $id];

        // Test for SUCCESS. Rust stages a create, an update and a delete. Nothing is applied yet.
        $create = $rust->call('POST', $path, $direct, $staged + [$itemId => 'added', 'data' => ['label' => 'added']], followRedirects: false);
        $this->assertSame(201, $create['headers']['status-code'], $create['body']['message'] ?? '');
        $this->assertSame('added', $create['body']['label']);
        $update = $rust->call('PATCH', "$path/kept", $direct, $staged + ['data' => ['label' => 'changed']], followRedirects: false);
        $this->assertSame(200, $update['headers']['status-code'], $update['body']['message'] ?? '');
        $this->assertSame('changed', $update['body']['label']);
        $delete = $rust->call('DELETE', "$path/gone", $direct, $staged, followRedirects: false);
        $this->assertSame(204, $delete['headers']['status-code']);
        $this->assertSame(3, $php->call('GET', "/$api/transactions/$id", $key)['body']['operations']);
        $this->assertSame(404, $php->call('GET', "$path/added", $key)['headers']['status-code']);
        $this->assertSame('kept', $php->call('GET', "$path/kept", $key)['body']['label']);
        $this->assertSame(200, $php->call('GET', "$path/gone", $key)['headers']['status-code']);

        // PHP commits what Rust staged.
        $commit = $php->call('PATCH', "/$api/transactions/$id", $key, ['commit' => true]);
        $this->assertSame(200, $commit['headers']['status-code'], $commit['body']['message'] ?? '');
        $this->assertSame('committed', $commit['body']['status']);
        $added = $php->call('GET', "$path/added", $key);
        $this->assertSame(200, $added['headers']['status-code']);
        $this->assertSame('added', $added['body']['label']);
        $this->assertSame('changed', $php->call('GET', "$path/kept", $key)['body']['label']);
        $this->assertSame(404, $php->call('GET', "$path/gone", $key)['headers']['status-code']);

        // Test for FAILURE. Rust refuses to stage into a committed transaction and changes nothing.
        $late = $rust->call('PATCH', "$path/kept", $direct, $staged + ['data' => ['label' => 'late']], followRedirects: false);
        $this->assertSame(400, $late['headers']['status-code']);
        $this->assertSame('transaction_not_ready', $late['body']['type']);
        $this->assertSame('changed', $php->call('GET', "$path/kept", $key)['body']['label']);
    }

    public static function pairs(): \Iterator
    {
        yield 'PHP with PHP' => ['php', 'php'];
        yield 'Rust with Rust' => ['rust', 'rust'];
        yield 'PHP with Rust' => ['php', 'rust'];
    }

    #[Group('mariadbRowLocks')]
    #[DataProvider('pairs')]
    public function testStageConcurrently(string $first, string $second): void
    {
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust === '' || System::getEnv('_APP_DB_ADAPTER') !== 'mariadb') {
            $this->markTestSkipped('Requires the Rust API and MariaDB row locks');
        }

        $endpoints = ['php' => 'http://appwrite/v1', 'rust' => $rust];
        $php = (new Client())->setEndpoint($endpoints['php']);
        $headers = [
            'host' => parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            ...$this->getHeaders(),
        ];
        $database = Id::unique();
        $created = $php->call('POST', '/databases', $headers, ['databaseId' => $database, 'name' => 'Staging']);
        $this->assertSame(201, $created['headers']['status-code']);
        $collection = $php->call('POST', "/databases/$database/collections", $headers, [
            'collectionId' => 'records',
            'name' => 'Records',
            'attributes' => [['key' => 'label', 'type' => 'varchar', 'size' => 16]],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $transaction = $php->call('POST', '/databases/transactions', $headers);
        $this->assertSame(201, $transaction['headers']['status-code']);
        $id = $transaction['body']['$id'];
        $path = "/databases/transactions/$id/operations";

        [$db, $table, $logs] = $this->transactionTables($headers['x-appwrite-project']);
        $operation = static fn (string $key): array => [
            'action' => 'create',
            'databaseId' => $database,
            'collectionId' => 'records',
            'documentId' => $key,
            'data' => ['label' => $key],
        ];

        // Test for SUCCESS. Both requests must stage exactly once, in either order.
        $expected = [];
        foreach ([0, 99] as $start) {
            if ($start === 99) {
                // Leave just one slot. Use real operations so the counter and log must agree.
                $fill = [];
                for ($i = 2; $i < $start; $i++) {
                    $expected[] = "fill$i";
                    $fill[] = $operation("fill$i");
                }
                $seed = $php->call('POST', $path, $headers, ['operations' => $fill]);
                $this->assertSame(201, $seed['headers']['status-code']);
                $this->assertSame($start, $seed['body']['operations']);
            }

            $requests = [];
            foreach ([$first, $second] as $index => $runtime) {
                // The loop marker prevents a Rust decline from reaching PHP.
                $extra = $runtime === 'rust' ? ['x-appwrite-fallback' => '1'] : [];
                $body = ['operations' => [$operation("race{$start}_$index")]];
                $requests[] = ['POST', $path, $headers + $extra, $body, $endpoints[$runtime]];
            }
            $responses = $this->race($db, $table, $id, $requests);
            $counts = [];
            foreach ($responses as $index => $response) {
                $body = $response['body'];
                if ($response['headers']['status-code'] === 201) {
                    $counts[] = $body['operations'];
                    $expected[] = "race{$start}_$index";
                    continue;
                }

                // Test for FAILURE. The loser sees the count under the lock, not the initial 99.
                $this->assertSame(99, $start);
                $this->assertSame(400, $response['headers']['status-code']);
                $this->assertSame('transaction_limit_exceeded', $body['type']);
                $this->assertSame('Transaction already has 100 operations, adding 1 would exceed the maximum of 100', $body['message']);
            }
            sort($counts);
            $this->assertSame($start === 0 ? [1, 2] : [100], $counts);

            $read = $db->prepare("SELECT operations FROM $table WHERE _uid = ?");
            $read->execute([$id]);
            $this->assertSame(count($expected), $read->fetchColumn());
            $entries = $db->prepare("SELECT documentId FROM $logs WHERE transactionInternalId = (SELECT _id FROM $table WHERE _uid = ?)");
            $entries->execute([$id]);
            $this->assertEqualsCanonicalizing($expected, $entries->fetchAll(PDO::FETCH_COLUMN));
        }
    }
}
