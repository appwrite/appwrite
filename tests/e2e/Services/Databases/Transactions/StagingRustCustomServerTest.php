<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases\Transactions;

use Appwrite\Database\Factory;
use PDO;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\System\System;

final class StagingRustCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;

    public static function pairs(): \Iterator
    {
        yield 'PHP with PHP' => ['php', 'php'];
        yield 'Rust with Rust' => ['rust', 'rust'];
        yield 'PHP with Rust' => ['php', 'rust'];
    }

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

        $host = System::getEnv('_APP_DB_HOST');
        $port = System::getEnv('_APP_DB_PORT', '3306');
        $schema = System::getEnv('_APP_DB_SCHEMA', 'appwrite');
        $db = new PDO("mysql:host=$host;port=$port;dbname=$schema", System::getEnv('_APP_DB_USER'), System::getEnv('_APP_DB_PASS'), [
            PDO::ATTR_EMULATE_PREPARES => false,
        ]);
        $project = $db->prepare('SELECT _id FROM _console_projects WHERE _uid = ?');
        $project->execute([$headers['x-appwrite-project']]);
        $sequence = $project->fetchColumn();
        $this->assertIsInt($sequence);
        $namespace = Factory::projectNamespace();
        $table = "{$namespace}_transactions";
        $logs = "{$namespace}_transactionLogs";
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

    private function race(PDO $db, string $table, string $id, array $requests): array
    {
        // Hold the transaction row until both servers reach the locking read.
        // PROCESSLIST shows this database user's own sessions without global privileges.
        $lock = $db->prepare("SELECT _id FROM $table WHERE _uid = ? FOR UPDATE");
        $waiting = $db->prepare("SELECT COUNT(*) FROM information_schema.PROCESSLIST
            WHERE ID <> CONNECTION_ID() AND LOCATE(?, INFO) > 0 AND INFO LIKE '%FOR UPDATE%'");
        $db->beginTransaction();
        try {
            $lock->execute([$id]);
            $this->assertIsInt($lock->fetchColumn());
            $deadline = microtime(true) + 10;
            $responses = $this->client->callConcurrently($requests, onProgress: function () use ($db, $waiting, $table, $deadline): void {
                if (!$db->inTransaction()) {
                    return;
                }
                $waiting->execute([$table]);
                if ($waiting->fetchColumn() === 2) {
                    $db->commit();
                } elseif (microtime(true) >= $deadline) {
                    $this->fail('Both staging requests must reach the MariaDB row lock together');
                }
            });
            $this->assertFalse($db->inTransaction(), 'Requests finished without contending for the transaction row');
            return $responses;
        } finally {
            if ($db->inTransaction()) {
                $db->rollBack();
            }
        }
    }
}
