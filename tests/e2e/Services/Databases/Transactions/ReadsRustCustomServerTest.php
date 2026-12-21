<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases\Transactions;

use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Operator;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

final class ReadsRustCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;

    private Client $php;
    private Client $rust;
    private array $headers;

    protected function setUp(): void
    {
        parent::setUp();

        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '') {
            $this->markTestSkipped('Requires the Rust API');
        }

        // Address each runtime directly. The proxy also serves writes such as PUT through Rust.
        $this->php = (new Client())->setEndpoint('http://appwrite/v1');
        $this->rust = (new Client())->setEndpoint($endpoint);
        $this->headers = [
            'host' => \parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    public function testCreateTransactionsAcrossBothApis(): void
    {
        $project = $this->getProject()['$id'];
        $owner = $this->headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        $other = $this->headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        $denied = $this->headers + ['x-appwrite-key' => $this->getNewKey(['databases.read'])];

        foreach (['/databases/transactions', '/tablesdb/transactions'] as $path) {
            foreach ([
                [$owner, [], 201, 300],
                [$owner, ['ttl' => 60], 201, 60],
                [$owner, ['ttl' => 3600], 201, 3600],
                [$owner, ['ttl' => 59], 400, null],
                [$owner, ['ttl' => 3601], 400, null],
                [$denied, [], 401, null],
            ] as [$headers, $params, $status, $ttl]) {
                $reference = $this->php->call(Client::METHOD_POST, $path, $headers, $params, followRedirects: false);
                $actual = $this->rust->call(Client::METHOD_POST, $path, $headers + ['x-appwrite-fallback' => '1'], $params, followRedirects: false);
                $this->assertSame($status, $reference['headers']['status-code']);
                $this->assertSame($status, $actual['headers']['status-code']);
                if ($status !== 201) {
                    $this->assertSame($reference['body']['type'], $actual['body']['type']);
                    continue;
                }

                // IDs and timestamps vary per creation. Check each full response against the persisted transaction.
                foreach ([$reference['body'], $actual['body']] as $transaction) {
                    $this->assertSame('pending', $transaction['status']);
                    $this->assertSame(0, $transaction['operations']);
                    $this->assertEqualsWithDelta($ttl, strtotime($transaction['expiresAt']) - strtotime($transaction['$createdAt']), 1);
                    $url = $path . '/' . $transaction['$id'];
                    $read = $this->php->call(Client::METHOD_GET, $url, $owner);
                    $this->assertSame(200, $read['headers']['status-code']);
                    $this->assertSame($transaction, $read['body']);
                    $hidden = $this->php->call(Client::METHOD_GET, $url, $other);
                    $this->assertSame(404, $hidden['headers']['status-code']);
                    $this->assertSame('transaction_not_found', $hidden['body']['type']);
                }
            }
        }
    }

    public function testTransactionListsAcrossBothApis(): void
    {
        $project = $this->getProject()['$id'];
        $owner = $this->headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        $other = $this->headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        // The second transaction lasts 120 seconds, so expiry order reverses creation order.
        $legacy = $this->php->call(Client::METHOD_POST, '/databases/transactions', $owner, ['ttl' => 3600]);
        $this->assertSame(201, $legacy['headers']['status-code']);
        $first = $legacy['body']['$id'];
        $second = $this->startTransaction($owner);
        $filters = [Query::equal('$id', [$first, $second])->toString(), Query::equal('status', ['pending'])->toString()];
        $after = Query::cursorAfter(new Document(['$id' => $first]))->toString();
        $before = Query::cursorBefore(new Document(['$id' => $second]))->toString();
        $byExpiry = [...$filters, Query::orderAsc('expiresAt')->toString()];
        $afterSecond = Query::cursorAfter(new Document(['$id' => $second]))->toString();
        $beforeFirst = Query::cursorBefore(new Document(['$id' => $first]))->toString();
        $earlier = Query::lessThan('expiresAt', $legacy['body']['expiresAt'])->toString();
        $denied = $this->headers + ['x-appwrite-key' => $this->getNewKey(['databases.read'])];

        foreach (['/databases/transactions', '/tablesdb/transactions'] as $path) {
            foreach ([
                [$owner, ['queries' => $filters], 200, 2, [$first, $second]],
                [$owner, ['queries' => [...$filters, Query::limit(1)->toString()]], 200, 2, [$first]],
                [$owner, ['queries' => [...$filters, $after], 'total' => false], 200, 0, [$second]],
                [$owner, ['queries' => [...$filters, $before], 'total' => true], 200, 2, [$first]],
                [$owner, ['queries' => $byExpiry], 200, 2, [$second, $first]],
                [$owner, ['queries' => [...$byExpiry, $afterSecond]], 200, 2, [$first]],
                [$owner, ['queries' => [...$byExpiry, $beforeFirst]], 200, 2, [$second]],
                [$owner, ['queries' => [...$filters, $earlier]], 200, 1, [$second]],
                [$owner, ['queries' => [...$filters, Query::offset(2)->toString()]], 200, 2, []],
                [$owner, ['queries' => [Query::equal('type', ['legacy'])->toString()]], 400, null, null],
                [$owner, ['queries' => $filters, 'total' => 'invalid'], 400, null, null],
                [$other, ['queries' => $filters], 200, 0, []],
                [$other, ['queries' => [$after]], 400, null, null],
                [$denied, [], 401, null, null],
            ] as [$headers, $params, $status, $total, $ids]) {
                $reference = $this->php->call(Client::METHOD_GET, $path, $headers, $params, decode: $status !== 200, followRedirects: false);
                $actual = $this->rust->call(Client::METHOD_GET, $path, $headers + ['x-appwrite-fallback' => '1'], $params, decode: $status !== 200, followRedirects: false);
                $this->assertSame($status, $reference['headers']['status-code']);
                $this->assertSame($status, $actual['headers']['status-code']);
                if ($status !== 200) {
                    $this->assertSame($reference['body']['type'], $actual['body']['type']);
                    continue;
                }

                $this->assertSame(0, \strcmp($reference['body'], $actual['body']), "Response bytes differ for $path");
                $list = \json_decode($actual['body'], true, flags: JSON_THROW_ON_ERROR);
                $this->assertSame($total, $list['total']);
                $this->assertSame($ids, \array_column($list['transactions'], '$id'));
            }

            $routed = $this->client->call(Client::METHOD_GET, "$path/$first", $owner, followRedirects: false);
            $this->assertSame(200, $routed['headers']['status-code']);
            $this->assertSame($first, $routed['body']['$id']);

            foreach ([
                [$owner, $first, 200],
                [$owner, $second, 200],
                [$owner, '_invalid', 400],
                [$other, $first, 404],
                [$owner, Id::unique(), 404],
                [$denied, $first, 401],
            ] as [$headers, $target, $status]) {
                $reference = $this->php->call(Client::METHOD_GET, "$path/$target", $headers, decode: $status !== 200, followRedirects: false);
                $actual = $this->rust->call(Client::METHOD_GET, "$path/$target", $headers + ['x-appwrite-fallback' => '1'], decode: $status !== 200, followRedirects: false);
                $this->assertSame($status, $reference['headers']['status-code']);
                $this->assertSame($status, $actual['headers']['status-code']);
                if ($status === 200) {
                    $this->assertSame(0, \strcmp($reference['body'], $actual['body']), "Transaction bytes differ for $path");
                    $this->assertSame($target, \json_decode($actual['body'], true, flags: JSON_THROW_ON_ERROR)['$id']);
                } else {
                    $this->assertSame($reference['body']['type'], $actual['body']['type']);
                }
            }
        }
    }

    public static function outcomes(): \Generator
    {
        yield 'rollback' => ['rollback'];
        yield 'commit' => ['commit'];
    }

    #[DataProvider('outcomes')]
    public function testTransactionReadsAfterPhpStagesRowChanges(string $finish): void
    {
        $project = $this->getProject()['$id'];
        $owner = $this->headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        $other = $this->headers + ['cookie' => "a_session_$project=" . $this->getUser(true)['session']];
        $rows = $this->rows([
            ['key' => 'title', 'type' => 'varchar', 'size' => 64, 'required' => true],
            ['key' => 'count', 'type' => 'integer', 'required' => true],
            ['key' => 'tags', 'type' => 'varchar', 'size' => 64, 'array' => true, 'required' => true],
        ]);
        $original = ['title' => 'First', 'count' => 1, 'tags' => ['a', 'b']];
        $updated = ['title' => 'Second', 'count' => 2, 'tags' => ['b', 'a', 'b']];
        $upserted = ['title' => 'Third', 'count' => 3, 'tags' => ['c']];
        foreach (['stored', 'removable'] as $rowId) {
            $seed = $this->php->call(Client::METHOD_POST, $rows, $owner, ['rowId' => $rowId, 'data' => $original]);
            $this->assertSame(201, $seed['headers']['status-code']);
        }

        $id = $this->startTransaction($owner);
        $tx = ['transactionId' => $id];

        // Warm both readers before the first stage, including the empty operation list.
        $warm = $this->assertRowView("{$rows}/stored", $owner, $tx, $original);
        $this->assertRowView("{$rows}/new", $owner, $tx, null);
        $this->assertRowView("{$rows}/new", $other, $tx, null);
        $this->assertRowView("{$rows}/stored", $other, $tx, $original);
        $this->assertRowView("{$rows}/removable", $owner, $tx, $original);
        $this->assertRowView("{$rows}/removable", $other, $tx, $original);

        $created = $this->php->call(Client::METHOD_POST, $rows, $owner, $tx + ['rowId' => 'new', 'data' => $original]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertRowView("{$rows}/new", $owner, $tx, $original);
        $this->assertRowView("{$rows}/new", $other, $tx, null);

        $changed = $this->php->call(Client::METHOD_PATCH, "{$rows}/stored", $owner, $tx + ['data' => $updated]);
        $this->assertSame(200, $changed['headers']['status-code']);
        $staged = $this->assertRowView("{$rows}/stored", $owner, $tx, $updated);
        $this->assertSame($warm['$updatedAt'], $staged['$updatedAt']);
        $this->assertRowView("{$rows}/stored", $other, $tx, $original);

        $put = $this->php->call(Client::METHOD_PUT, "{$rows}/stored", $owner, $tx + ['data' => $upserted]);
        $this->assertSame(201, $put['headers']['status-code']);
        $this->assertRowView("{$rows}/stored", $owner, $tx, $upserted);
        $this->assertRowView("{$rows}/stored", $other, $tx, $original);

        foreach (['new' => null, 'removable' => $original] as $rowId => $outside) {
            $path = "{$rows}/{$rowId}";
            $deleted = $this->php->call(Client::METHOD_DELETE, $path, $owner, $tx);
            $this->assertSame(204, $deleted['headers']['status-code']);
            $this->assertRowView($path, $owner, $tx, null);
            $this->assertRowView($path, $other, $tx, $outside);
        }

        // A posted ID filter must apply the transaction only for its owner.
        $params = $tx + ['queries' => [Query::equal('$id', ['stored', 'removable', 'new'])->toString()]];
        foreach ([[$owner, ['stored'], 'Third'], [$other, ['stored', 'removable'], 'First']] as [$observer, $expected, $title]) {
            $reference = $this->php->call(Client::METHOD_POST, "$rows/query", $observer, $params, followRedirects: false);
            $actual = $this->rust->call(Client::METHOD_POST, "$rows/query", $observer + ['x-appwrite-fallback' => '1'], $params, followRedirects: false);
            $this->assertSame(200, $reference['headers']['status-code']);
            $this->assertSame(200, $actual['headers']['status-code']);
            $this->assertSame($expected, \array_column($actual['body']['rows'], '$id'));
            $this->assertSame(\count($expected), $actual['body']['total']);
            $this->assertSame($title, $actual['body']['rows'][0]['title']);
            $this->assertEquals($reference['body'], $actual['body']);
        }

        $finished = $this->php->call(Client::METHOD_PATCH, "/tablesdb/transactions/{$id}", $owner, [$finish => true]);
        $this->assertSame(200, $finished['headers']['status-code']);
        $expected = $finish === 'commit' ? $upserted : $original;
        $this->assertRowView("{$rows}/stored", $owner, $tx, $expected);
        $this->assertRowView("{$rows}/stored", $other, [], $expected);
        foreach ([$owner, $other] as $observer) {
            $this->assertRowView("{$rows}/new", $observer, [], null);
            $this->assertRowView("{$rows}/removable", $observer, [], $finish === 'commit' ? null : $original);
        }
    }

    public function testCreateItemsAcrossBothApis(): void
    {
        $key = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'position', 'type' => 'integer', 'required' => true]], $database);

        foreach ([
            ["/databases/$database/collections/books/documents", 'documentId', 'documents'],
            [$rows, 'rowId', 'rows'],
        ] as [$path, $idParam, $resource]) {
            $duplicateType = $resource === 'documents' ? 'document_already_exists' : 'row_already_exists';
            foreach ([$this->php, $this->rust] as $writer) {
                $id = Id::unique();
                $payload = [$idParam => $id, 'data' => ['position' => 1], 'permissions' => [Permission::read(Role::users())]];
                $headers = $writer === $this->rust ? $key + ['x-appwrite-fallback' => '1'] : $key;
                $created = $writer->call(Client::METHOD_POST, $path, $headers, $payload, followRedirects: false);
                $this->assertSame(201, $created['headers']['status-code']);
                $this->assertSame($id, $created['body']['$id']);
                $this->assertSame($payload['permissions'], $created['body']['$permissions']);

                $payload['data']['position'] = 2;
                $duplicate = $writer->call(Client::METHOD_POST, $path, $headers, $payload, followRedirects: false);
                $this->assertSame(409, $duplicate['headers']['status-code']);
                $this->assertSame($duplicateType, $duplicate['body']['type']);
                $stored = $this->php->call(Client::METHOD_GET, "$path/$id", $key);
                $this->assertSame(200, $stored['headers']['status-code']);
                $this->assertSame(1, $stored['body']['position']);
                \ksort($created['body']);
                \ksort($stored['body']);
                $this->assertSame($created['body'], $stored['body']);
            }

            // Rust must decline the entire batch before PHP creates either record.
            $batch = [['$id' => Id::unique(), 'position' => 3], ['$id' => Id::unique(), 'position' => 4]];
            $payload = [$resource => $batch];
            $refused = $this->rust->call(Client::METHOD_POST, $path, $key + ['x-appwrite-fallback' => '1'], $payload, followRedirects: false);
            $this->assertSame(405, $refused['headers']['status-code']);
            $this->assertSame('bulk', $refused['headers']['x-appwrite-unported-reason'] ?? null);
            foreach ($batch as $item) {
                $this->assertRowView($rows . '/' . $item['$id'], $key, [], null);
            }

            $bulk = $this->client->call(Client::METHOD_POST, $path, $key, $payload, followRedirects: false);
            $this->assertSame(201, $bulk['headers']['status-code']);
            $this->assertSame(2, $bulk['body']['total']);
            $this->assertSame(\array_column($batch, '$id'), \array_column($bulk['body'][$resource], '$id'));
            foreach ($batch as $item) {
                $this->assertRowView($rows . '/' . $item['$id'], $key, [], ['position' => $item['position']]);
            }
        }
    }

    public function testStageCreateWithoutChangingRelationships(): void
    {
        $key = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'position', 'type' => 'integer', 'required' => true]], $database);
        $collections = "/databases/$database/collections";
        $authors = $this->php->call(Client::METHOD_POST, $collections, $key, ['collectionId' => 'authors', 'name' => 'Authors']);
        $this->assertSame(201, $authors['headers']['status-code']);
        $attributes = "$collections/books/attributes";
        $link = $this->php->call(Client::METHOD_POST, "$attributes/relationship", $key, [
            'relatedCollectionId' => 'authors',
            'type' => 'manyToOne',
            'key' => 'author',
        ]);
        $this->assertSame(202, $link['headers']['status-code']);
        $this->assertEventually(function () use ($key, $attributes) {
            $attribute = $this->php->call(Client::METHOD_GET, "$attributes/author", $key);
            $this->assertSame('available', $attribute['body']['status'] ?? null);
        }, 360000, 500);

        foreach (["$collections/books/documents" => 'documentId', $rows => 'rowId'] as $path => $param) {
            $id = Id::unique();
            $responses = [];
            foreach ([$this->php, $this->rust] as $writer) {
                $tx = $this->startTransaction($key);
                try {
                    $headers = $writer === $this->rust ? $key + ['x-appwrite-fallback' => '1'] : $key;
                    $payload = [$param => $id, 'data' => ['position' => 3], 'transactionId' => $tx];
                    $created = $writer->call(Client::METHOD_POST, $path, $headers, $payload, followRedirects: false);
                    $this->assertSame(201, $created['headers']['status-code']);
                    $responses[] = $created['body'];
                    $this->assertRowView("$rows/$id", $key, [], null);
                    $staged = $this->php->call(Client::METHOD_GET, "$rows/$id", $key, ['transactionId' => $tx]);
                    $this->assertSame(200, $staged['headers']['status-code']);
                    $this->assertSame(3, $staged['body']['position']);
                } finally {
                    $rolledBack = $this->php->call(Client::METHOD_PATCH, "/tablesdb/transactions/$tx", $key, ['rollback' => true]);
                    $this->assertSame(200, $rolledBack['headers']['status-code']);
                }
            }
            $this->assertEquals($responses[0], $responses[1]);
        }
    }

    public function testGetItemsAcrossBothApis(): void
    {
        $key = $this->headers + $this->getHeaders();
        $denied = $this->headers + ['x-appwrite-key' => $this->getNewKey(['databases.read'])];
        $database = Id::unique();
        $rows = $this->rows([
            ['key' => 'position', 'type' => 'integer', 'required' => true],
            ['key' => 'label', 'type' => 'varchar', 'size' => 32],
        ], $database);
        $documents = "/databases/$database/collections/books/documents";
        $created = $this->php->call(Client::METHOD_POST, $rows, $key, [
            'rowId' => 'stored',
            'data' => ['position' => 3, 'label' => 'first'],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);

        foreach ([$documents, $rows] as $path) {
            foreach ([
                [$key, 'stored', [], 200],
                [$key, 'stored', ['queries' => [Query::select(['position'])->toString()]], 200],
                [$key, 'absent', [], 404],
                [$denied, 'stored', [], 401],
            ] as [$headers, $id, $params, $status]) {
                $reference = $this->php->call(Client::METHOD_GET, "$path/$id", $headers, $params, followRedirects: false);
                $actual = $this->rust->call(Client::METHOD_GET, "$path/$id", $headers + ['x-appwrite-fallback' => '1'], $params, followRedirects: false);
                $this->assertSame($status, $reference['headers']['status-code']);
                $this->assertSame($status, $actual['headers']['status-code']);
                if ($status !== 200) {
                    $this->assertSame($reference['body']['type'], $actual['body']['type']);
                    continue;
                }

                $this->assertSame(3, $actual['body']['position']);
                if ($params === []) {
                    $this->assertSame('first', $actual['body']['label']);
                } else {
                    $this->assertArrayNotHasKey('label', $actual['body']);
                }
                \ksort($reference['body']);
                \ksort($actual['body']);
                $this->assertSame($reference['body'], $actual['body']);
            }
        }
    }

    public function testStageOperationsAcrossBothApis(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'position', 'type' => 'integer', 'required' => true]], $database);

        foreach ([
            ['databases', 'collectionId', 'documentId'],
            ['tablesdb', 'tableId', 'rowId'],
        ] as [$api, $container, $item]) {
            // PHP stages both bulk operations. Each runtime commits directly with fallback disabled.
            foreach ([$this->php, $this->rust] as $finisher) {
                $id = $this->startTransaction($headers);
                $transaction = "/$api/transactions/$id";
                $batch = [['$id' => Id::unique(), 'position' => 5], ['$id' => Id::unique(), 'position' => 6]];
                $upserts = [['$id' => $batch[0]['$id'], 'position' => 7], ['$id' => Id::unique(), 'position' => 8]];
                $expected = [$upserts[0], $batch[1], $upserts[1]];
                $staged = $this->php->call(Client::METHOD_POST, "$transaction/operations", $headers, [
                    'operations' => [
                        ['databaseId' => $database, $container => 'books', 'action' => 'bulkCreate', 'data' => $batch],
                        ['databaseId' => $database, $container => 'books', 'action' => 'bulkUpsert', 'data' => $upserts],
                    ],
                ]);
                $this->assertSame(201, $staged['headers']['status-code']);
                $this->assertSame(2, $staged['body']['operations']);
                foreach ($expected as $row) {
                    $this->assertRowView($rows . '/' . $row['$id'], $headers, [], null);
                }
                $finished = $finisher->call(Client::METHOD_PATCH, $transaction, $headers + ['x-appwrite-fallback' => '1'], ['commit' => true], followRedirects: false);
                $this->assertSame(200, $finished['headers']['status-code']);
                $this->assertSame('committed', $finished['body']['status']);
                $this->assertSame(2, $finished['body']['operations']);
                foreach ($expected as $row) {
                    $this->assertRowView($rows . '/' . $row['$id'], $headers, [], ['position' => $row['position']]);
                }

                $id = $this->startTransaction($headers);
                $transaction = "/$api/transactions/$id";
                $queries = [Query::equal('$id', [$expected[0]['$id'], $expected[2]['$id']])->toString()];
                $updates = [Query::equal('$id', [$expected[1]['$id'], $expected[2]['$id']])->toString()];
                $staged = $this->php->call(Client::METHOD_POST, "$transaction/operations", $headers, [
                    'operations' => [
                        ['databaseId' => $database, $container => 'books', 'action' => 'bulkUpdate', 'data' => ['queries' => $updates, 'data' => ['position' => 9]]],
                        ['databaseId' => $database, $container => 'books', 'action' => 'bulkDelete', 'data' => ['queries' => $queries]],
                    ],
                ]);
                $this->assertSame(201, $staged['headers']['status-code']);
                $finished = $finisher->call(Client::METHOD_PATCH, $transaction, $headers + ['x-appwrite-fallback' => '1'], ['commit' => true], followRedirects: false);
                $this->assertSame(200, $finished['headers']['status-code']);
                $this->assertSame('committed', $finished['body']['status']);
                foreach ($expected as $index => $row) {
                    $this->assertRowView($rows . '/' . $row['$id'], $headers, [], $index === 1 ? ['position' => 9] : null);
                }
            }

            foreach (['rollback', 'commit'] as $finish) {
                foreach ([$this->php, $this->rust] as $writer) {
                    $id = $this->startTransaction($headers);
                    $transaction = "/$api/transactions/$id";
                    $record = Id::unique();
                    $target = ['databaseId' => $database, $container => 'books', $item => $record];
                    $batch = ['operations' => [
                        $target + ['action' => 'create', 'data' => ['position' => 1]],
                        $target + ['action' => 'update', 'data' => ['position' => 2]],
                    ]];
                    $staged = $writer->call(Client::METHOD_POST, "$transaction/operations", $headers + ['x-appwrite-fallback' => '1'], $batch, followRedirects: false);
                    $this->assertSame(201, $staged['headers']['status-code']);
                    $this->assertSame(2, $staged['body']['operations']);
                    $stored = $this->php->call(Client::METHOD_GET, $transaction, $headers);
                    $this->assertSame(200, $stored['headers']['status-code']);
                    $this->assertSame($staged['body'], $stored['body']);

                    // A missing second record must leave the earlier batch intact, including its timestamp.
                    $missing = $target;
                    $missing[$item] = Id::unique();
                    $rejected = $writer->call(Client::METHOD_POST, "$transaction/operations", $headers + ['x-appwrite-fallback' => '1'], [
                        'operations' => [
                            $target + ['action' => 'update', 'data' => ['position' => 3]],
                            $missing + ['action' => 'update', 'data' => ['position' => 4]],
                        ],
                    ], followRedirects: false);
                    $this->assertSame(404, $rejected['headers']['status-code']);
                    $this->assertSame($api === 'tablesdb' ? 'row_not_found' : 'document_not_found', $rejected['body']['type']);
                    $this->assertStringContainsString($missing[$item], (string) $rejected['body']['message']);
                    $unchanged = $this->php->call(Client::METHOD_GET, $transaction, $headers, followRedirects: false);
                    $this->assertSame(200, $unchanged['headers']['status-code']);
                    $this->assertSame($stored['body'], $unchanged['body']);

                    $path = "$rows/$record";
                    $this->assertRowView($path, $headers, [], null);
                    $this->assertRowView($path, $headers, ['transactionId' => $id], ['position' => 2]);
                    $finished = $this->php->call(Client::METHOD_PATCH, $transaction, $headers, [$finish => true]);
                    $this->assertSame(200, $finished['headers']['status-code']);
                    $this->assertRowView($path, $headers, [], $finish === 'commit' ? ['position' => 2] : null);
                }
            }
        }
    }

    public function testUpdateItemsAcrossBothApis(): void
    {
        $key = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'position', 'type' => 'integer', 'required' => true]], $database);
        $permissions = [Permission::read(Role::users())];

        foreach (["/databases/$database/collections/books/documents", $rows] as $path) {
            foreach ([$this->php, $this->rust] as $writer) {
                $id = Id::unique();
                $seed = $this->php->call(Client::METHOD_POST, $rows, $key, ['rowId' => $id, 'data' => ['position' => 3]]);
                $this->assertSame(201, $seed['headers']['status-code']);
                $headers = $writer === $this->rust ? $key + ['x-appwrite-fallback' => '1'] : $key;
                $url = "$path/$id";
                $increment = ['data' => ['position' => Operator::increment(2)->toString()]];
                $updated = $writer->call(Client::METHOD_PATCH, $url, $headers, $increment, followRedirects: false);
                $this->assertSame(200, $updated['headers']['status-code']);
                $this->assertSame(5, $updated['body']['position']);
                $this->assertSame($seed['body']['$permissions'], $updated['body']['$permissions']);

                $changed = $writer->call(Client::METHOD_PATCH, $url, $headers, ['permissions' => $permissions], followRedirects: false);
                $this->assertSame(200, $changed['headers']['status-code']);
                $this->assertSame($permissions, $changed['body']['$permissions']);
                $this->assertSame(5, $changed['body']['position']);

                $empty = $writer->call(Client::METHOD_PATCH, $url, $headers, [], followRedirects: false);
                $this->assertSame(400, $empty['headers']['status-code']);
                $this->assertSame($path === $rows ? 'row_missing_payload' : 'document_missing_payload', $empty['body']['type']);
                $stored = $this->php->call(Client::METHOD_GET, $url, $key);
                $this->assertSame(200, $stored['headers']['status-code']);
                \ksort($changed['body']);
                \ksort($stored['body']);
                $this->assertSame($changed['body'], $stored['body']);

                // An explicit empty permissions list clears the grants and preserves the data.
                $cleared = $writer->call(Client::METHOD_PATCH, $url, $headers, ['permissions' => []], followRedirects: false);
                $this->assertSame(200, $cleared['headers']['status-code']);
                $this->assertSame([], $cleared['body']['$permissions']);
                $this->assertSame(5, $cleared['body']['position']);
                $stored = $this->php->call(Client::METHOD_GET, $url, $key, followRedirects: false);
                $this->assertSame(200, $stored['headers']['status-code']);
                \ksort($cleared['body']);
                \ksort($stored['body']);
                $this->assertSame($cleared['body'], $stored['body']);
            }
        }
    }

    public function testStageCounterOperationsAcrossBothApis(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'balance', 'type' => 'integer', 'required' => true]], $database);

        foreach ([
            ['databases', 'collectionId', 'documentId', 'attribute'],
            ['tablesdb', 'tableId', 'rowId', 'column'],
        ] as [$api, $container, $item, $field]) {
            foreach ([$this->php, $this->rust] as $writer) {
                $id = $this->startTransaction($headers);
                $transaction = "/$api/transactions/$id";
                $record = Id::unique();
                $target = ['databaseId' => $database, $container => 'books', $item => $record];
                $batch = ['operations' => [
                    $target + ['action' => 'create', 'data' => ['balance' => 10]],
                    $target + ['action' => 'increment', 'data' => [$field => 'balance', 'value' => '3']],
                    $target + ['action' => 'decrement', 'data' => [$field => 'balance']],
                ]];
                $direct = $headers + ['x-appwrite-fallback' => '1'];
                $bad = $batch;
                $bad['operations'][2]['data']['value'] = 'three';
                $refused = $writer->call(Client::METHOD_POST, "$transaction/operations", $direct, $bad, followRedirects: false);
                $this->assertSame(400, $refused['headers']['status-code']);
                $this->assertStringEndsWith("Key 'value' must be a numeric value for decrement", $refused['body']['message']);
                $empty = $this->php->call(Client::METHOD_GET, $transaction, $headers);
                $this->assertSame(0, $empty['body']['operations']);

                $staged = $writer->call(Client::METHOD_POST, "$transaction/operations", $direct, $batch, followRedirects: false);
                $this->assertSame(201, $staged['headers']['status-code']);
                $this->assertSame(3, $staged['body']['operations']);
                $this->assertRowView("$rows/$record", $headers, ['transactionId' => $id], ['balance' => 12]);
                $this->assertRowView("$rows/$record", $headers, [], null);
                $finished = $this->php->call(Client::METHOD_PATCH, $transaction, $headers, ['commit' => true]);
                $this->assertSame(200, $finished['headers']['status-code']);
                $this->assertRowView("$rows/$record", $headers, [], ['balance' => 12]);
            }
        }
    }

    public function testStageUpsertsAcrossBothApis(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([
            ['key' => 'balance', 'type' => 'integer', 'required' => true],
            ['key' => 'position', 'type' => 'integer', 'required' => true],
        ], $database);

        foreach ([
            ['databases', 'collectionId', 'documentId'],
            ['tablesdb', 'tableId', 'rowId'],
        ] as [$api, $container, $item]) {
            foreach ([$this->php, $this->rust] as $writer) {
                $id = $this->startTransaction($headers);
                $transaction = "/$api/transactions/$id";
                $fresh = Id::unique();
                $stored = Id::unique();
                $original = ['balance' => 10, 'position' => 1];
                $seed = $this->php->call(Client::METHOD_POST, $rows, $headers, ['rowId' => $stored, 'data' => $original]);
                $this->assertSame(201, $seed['headers']['status-code']);
                $base = ['databaseId' => $database, $container => 'books', 'action' => 'upsert'];
                $operations = [
                    $base + [$item => $fresh, 'data' => ['balance' => 7, 'position' => 2]],
                    $base + [$item => $fresh, 'data' => ['balance' => 8]],
                    $base + [$item => $stored, 'data' => ['balance' => 11]],
                ];
                $staged = $writer->call(Client::METHOD_POST, "$transaction/operations", $headers + ['x-appwrite-fallback' => '1'], ['operations' => $operations], followRedirects: false);
                $this->assertSame(201, $staged['headers']['status-code']);
                $this->assertSame(3, $staged['body']['operations']);
                $this->assertRowView("$rows/$fresh", $headers, [], null);
                $this->assertRowView("$rows/$stored", $headers, [], $original);
                $expected = [$fresh => ['balance' => 8, 'position' => 2], $stored => ['balance' => 11, 'position' => 1]];
                foreach ($expected as $row => $values) {
                    $this->assertRowView("$rows/$row", $headers, ['transactionId' => $id], $values);
                }
                $finished = $this->php->call(Client::METHOD_PATCH, $transaction, $headers, ['commit' => true]);
                $this->assertSame(200, $finished['headers']['status-code']);
                foreach ($expected as $row => $values) {
                    $this->assertRowView("$rows/$row", $headers, [], $values);
                }
            }
        }
    }

    public function testStageBulkOperationsAcrossBothApis(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'balance', 'type' => 'integer', 'required' => true]], $database);

        foreach (['databases' => 'collectionId', 'tablesdb' => 'tableId'] as $api => $container) {
            foreach ([$this->php, $this->rust] as $writer) {
                $id = $this->startTransaction($headers);
                $transaction = "/$api/transactions/$id";
                $first = Id::unique();
                $second = Id::unique();
                $third = Id::unique();
                $base = ['databaseId' => $database, $container => 'books'];
                $operations = [
                    $base + ['action' => 'bulkCreate', 'data' => [['$id' => $first, 'balance' => 1], ['$id' => $second, 'balance' => 2]]],
                    $base + ['action' => 'bulkUpsert', 'data' => [['$id' => $second, 'balance' => 3], ['$id' => $third, 'balance' => 4]]],
                    $base + ['action' => 'bulkUpdate', 'data' => ['queries' => [Query::equal('$id', [$first])->toString(), Query::between('balance', 1, 2)->toString()], 'data' => ['balance' => 5]]],
                    $base + ['action' => 'bulkDelete', 'data' => ['queries' => [Query::equal('$id', [$third])->toString()]]],
                ];
                $staged = $writer->call(Client::METHOD_POST, "$transaction/operations", $headers + ['x-appwrite-fallback' => '1'], ['operations' => $operations], followRedirects: false);
                $this->assertSame(201, $staged['headers']['status-code']);
                $this->assertSame(4, $staged['body']['operations']);
                foreach ([$first, $second, $third] as $row) {
                    $this->assertRowView("$rows/$row", $headers, [], null);
                }
                $tx = ['transactionId' => $id];
                $this->assertRowView("$rows/$first", $headers, $tx, ['balance' => 5]);
                $this->assertRowView("$rows/$second", $headers, $tx, ['balance' => 3]);
                $this->assertRowView("$rows/$third", $headers, $tx, null);
                $finished = $this->php->call(Client::METHOD_PATCH, $transaction, $headers, ['commit' => true]);
                $this->assertSame(200, $finished['headers']['status-code']);
                $this->assertRowView("$rows/$first", $headers, [], ['balance' => 5]);
                $this->assertRowView("$rows/$second", $headers, [], ['balance' => 3]);
                $this->assertRowView("$rows/$third", $headers, [], null);
            }
        }
    }

    public function testEmptyBulkFiltersMatchOnlyRowsStagedSoFar(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'balance', 'type' => 'integer', 'required' => true]], $database);
        $id = $this->startTransaction($headers);
        $transaction = "/tablesdb/transactions/$id";
        $tx = ['transactionId' => $id];
        $base = ['databaseId' => $database, 'tableId' => 'books'];
        $first = Id::unique();
        $later = Id::unique();
        try {
            $created = $this->php->call(Client::METHOD_POST, "$transaction/operations", $headers, ['operations' => [
                $base + ['action' => 'bulkCreate', 'data' => [['$id' => $first, 'balance' => 1]]],
                $base + ['action' => 'bulkUpdate', 'data' => ['queries' => [], 'data' => ['balance' => 5]]],
            ]]);
            $this->assertSame(201, $created['headers']['status-code']);
            $this->assertRowView("$rows/$first", $headers, $tx, ['balance' => 5]);
            $changed = $this->rust->call(Client::METHOD_POST, "$transaction/operations", $headers + ['x-appwrite-fallback' => '1'], ['operations' => [
                $base + ['action' => 'bulkDelete', 'data' => ['queries' => []]],
                $base + ['action' => 'bulkCreate', 'data' => [['$id' => $later, 'balance' => 3]]],
            ]], followRedirects: false);
            $this->assertSame(201, $changed['headers']['status-code']);
            $this->assertRowView("$rows/$first", $headers, $tx, null);
            $this->assertRowView("$rows/$later", $headers, $tx, ['balance' => 3]);
        } finally {
            $finish = $this->php->call(Client::METHOD_PATCH, $transaction, $headers, ['rollback' => true]);
            $this->assertSame(200, $finish['headers']['status-code']);
        }
        $this->assertRowView("$rows/$later", $headers, [], null);
    }

    public function testMixedBatchFallsBackBeforeStagingAcrossBothApis(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $database = Id::unique();
        $rows = $this->rows([['key' => 'balance', 'type' => 'integer', 'required' => true]], $database);

        foreach ([
            ['databases', 'collectionId', 'documentId'],
            ['tablesdb', 'tableId', 'rowId'],
        ] as [$api, $container, $item]) {
            $counter = Id::unique();
            $record = Id::unique();
            $seed = $this->php->call(Client::METHOD_POST, $rows, $headers, ['rowId' => $counter, 'data' => ['balance' => 10]]);
            $this->assertSame(201, $seed['headers']['status-code']);
            $id = $this->startTransaction($headers);
            $transaction = "/$api/transactions/$id";
            $tx = ['transactionId' => $id];
            $target = ['databaseId' => $database, $container => 'books'];
            $batch = ['operations' => [
                $target + ['action' => 'bulkCreate', 'data' => [['$id' => $record, 'balance' => 1]]],
                $target + ['action' => 'bulkUpdate', 'data' => [
                    'queries' => [Query::or([Query::equal('balance', [1]), Query::equal('balance', [0])])->toString()],
                    'data' => ['balance' => 2],
                ]],
                $target + ['action' => 'upsert', $item => $counter, 'data' => ['balance' => 13]],
            ]];

            // The upsert needs the staged view after a filtered update. PHP replays the whole batch.
            $refused = $this->rust->call(Client::METHOD_POST, "$transaction/operations", $headers + ['x-appwrite-fallback' => '1'], $batch, followRedirects: false);
            $this->assertSame(405, $refused['headers']['status-code']);
            $this->assertSame('transaction', $refused['headers']['x-appwrite-unported-reason'] ?? null);
            $empty = $this->php->call(Client::METHOD_GET, $transaction, $headers);
            $this->assertSame(200, $empty['headers']['status-code']);
            $this->assertSame(0, $empty['body']['operations']);
            $this->assertRowView("$rows/$record", $headers, $tx, null);
            $this->assertRowView("$rows/$counter", $headers, $tx, ['balance' => 10]);

            $routed = $this->client->call(Client::METHOD_POST, "$transaction/operations", $headers, $batch, followRedirects: false);
            $this->assertSame('rust', $routed['headers']['x-appwrite-backend'] ?? null);
            $this->assertSame(201, $routed['headers']['status-code']);
            $this->assertSame(3, $routed['body']['operations']);
            $stored = $this->php->call(Client::METHOD_GET, $transaction, $headers, followRedirects: false);
            $this->assertSame(200, $stored['headers']['status-code']);
            $this->assertSame($routed['body'], $stored['body']);
            $pending = $this->php->call(Client::METHOD_GET, "$rows/$record", $headers, $tx);
            $this->assertSame(2, $pending['body']['balance']);
            $pending = $this->php->call(Client::METHOD_GET, "$rows/$counter", $headers, $tx);
            $this->assertSame(13, $pending['body']['balance']);
            $this->assertRowView("$rows/$record", $headers, [], null);
            $this->assertRowView("$rows/$counter", $headers, [], ['balance' => 10]);

            $commit = $this->php->call(Client::METHOD_PATCH, $transaction, $headers, ['commit' => true]);
            $this->assertSame(200, $commit['headers']['status-code']);
            $final = $this->php->call(Client::METHOD_GET, $transaction, $headers, followRedirects: false);
            $this->assertSame(200, $final['headers']['status-code']);
            $this->assertSame('committed', $final['body']['status']);
            $this->assertSame(3, $final['body']['operations']);
            $this->assertRowView("$rows/$record", $headers, [], ['balance' => 2]);
            $this->assertRowView("$rows/$counter", $headers, [], ['balance' => 13]);
        }
    }

    public function testPostedQueriesReadStagedChangesOnBothApis(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $rows = $this->rows([['key' => 'position', 'type' => 'integer', 'required' => true]]);
        $documents = \str_replace(['/tablesdb/', '/tables/', '/rows'], ['/databases/', '/collections/', '/documents'], $rows);
        $stored = $this->php->call(Client::METHOD_POST, $rows, $headers, [
            'rowId' => 'stored',
            'data' => ['position' => 2],
        ]);
        $this->assertSame(201, $stored['headers']['status-code']);
        $id = $this->startTransaction($headers);
        try {
            $created = $this->php->call(Client::METHOD_POST, $rows, $headers, [
                'transactionId' => $id,
                'rowId' => 'staged',
                'data' => ['position' => 1],
            ]);
            $this->assertSame(201, $created['headers']['status-code']);

            foreach (['rows' => $rows, 'documents' => $documents] as $resource => $path) {
                $both = Query::equal('$id', ['staged', 'stored'])->toString();
                foreach ([
                    [[$both], ['stored', 'staged'], 2],
                    [[$both, Query::offset(1)->toString(), Query::limit(1)->toString()], ['staged'], 2],
                    [[Query::notEqual('$id', 'stored')->toString()], ['staged'], 1],
                    [[Query::notEqual('$id', 'staged')->toString()], ['stored'], 1],
                ] as [$queries, $expected, $total]) {
                    $params = ['transactionId' => $id, 'queries' => $queries];
                    $reference = $this->php->call(Client::METHOD_GET, $path, $headers, $params, followRedirects: false);
                    $actual = $this->rust->call(Client::METHOD_GET, $path, $headers + ['x-appwrite-fallback' => '1'], $params, followRedirects: false);
                    $this->assertSame(200, $reference['headers']['status-code']);
                    $this->assertSame(200, $actual['headers']['status-code']);
                    $this->assertSame($expected, \array_column($actual['body'][$resource], '$id'));
                    $this->assertSame($total, $actual['body']['total']);
                    $this->assertEquals($reference['body'], $actual['body']);
                }

                $this->assertTransactionBypassesListCache($headers, $path, $resource, $id);
                $this->assertQueryLengthBoundary($headers, $path, $resource);
                foreach ([[], ['transactionId' => $id]] as $transaction) {
                    $params = $transaction + ['queries' => [Query::equal('position', [1])->toString()], 'total' => false];
                    foreach ([Client::METHOD_GET => $path, Client::METHOD_POST => "$path/query"] as $method => $url) {
                        $reference = $this->php->call($method, $url, $headers, $params, followRedirects: false);
                        $actual = $this->rust->call($method, $url, $headers + ['x-appwrite-fallback' => '1'], $params, followRedirects: false);
                        $this->assertSame(200, $reference['headers']['status-code']);
                        $this->assertSame(200, $actual['headers']['status-code']);
                        $this->assertSame(0, $actual['body']['total']);
                        $this->assertSame($transaction === [] ? [] : ['staged'], \array_column($actual['body'][$resource], '$id'));
                        $this->assertEquals($reference['body'], $actual['body']);
                    }
                }
            }
        } finally {
            $finish = $this->php->call(Client::METHOD_PATCH, "/tablesdb/transactions/{$id}", $headers, ['rollback' => true]);
            $this->assertSame(200, $finish['headers']['status-code']);
        }
    }

    private function assertQueryLengthBoundary(array $headers, string $path, string $resource): void
    {
        // Padding inside the JSON object changes its length without changing the query.
        $limit = Query::limit(1)->toString();
        $boundary = \substr_replace($limit, \str_repeat(' ', 4096 - \strlen($limit)), 1, 0);
        $long = \substr_replace($boundary, ' ', 1, 0);
        $this->assertSame(4096, \strlen($boundary));
        $this->assertSame(4097, \strlen($long));

        $expected = null;
        foreach ([$this->php, $this->rust] as $client) {
            $direct = $client === $this->rust ? $headers + ['x-appwrite-fallback' => '1'] : $headers;
            $allowed = $client->call(Client::METHOD_GET, $path, $direct, ['queries' => [$boundary]], followRedirects: false);
            $this->assertSame(200, $allowed['headers']['status-code']);
            $this->assertSame(['stored'], \array_column($allowed['body'][$resource], '$id'));
            $expected ??= $allowed['body'];
            $this->assertEquals($expected, $allowed['body']);

            $params = ['queries' => [$long]];
            $rejected = $client->call(Client::METHOD_GET, $path, $direct, $params, followRedirects: false);
            $this->assertSame(400, $rejected['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $rejected['body']['type']);
            $posted = $client->call(Client::METHOD_POST, "$path/query", $direct, $params, followRedirects: false);
            $this->assertSame(200, $posted['headers']['status-code']);
            $this->assertEquals($expected, $posted['body']);
        }
    }

    private function assertTransactionBypassesListCache(array $headers, string $path, string $resource, string $id): void
    {
        $params = ['ttl' => 60];
        $warm = $this->php->call(Client::METHOD_GET, $path, $headers, $params, followRedirects: false);
        $this->assertSame(200, $warm['headers']['status-code']);
        $this->assertSame(1, $warm['body']['total']);
        $this->assertSame(['stored'], \array_column($warm['body'][$resource], '$id'));

        foreach ([$this->rust, $this->php] as $client) {
            $requestHeaders = $client === $this->rust ? $headers + ['x-appwrite-fallback' => '1'] : $headers;
            foreach ([Client::METHOD_GET => $path, Client::METHOD_POST => "$path/query"] as $method => $url) {
                $inside = $client->call($method, $url, $requestHeaders, $params + ['transactionId' => $id], followRedirects: false);
                $this->assertSame(200, $inside['headers']['status-code']);
                $this->assertArrayNotHasKey('x-appwrite-cache', $inside['headers']);
                $this->assertSame(2, $inside['body']['total']);
                $this->assertEqualsCanonicalizing(['stored', 'staged'], \array_column($inside['body'][$resource], '$id'));

                // The transaction must neither consume nor replace the cached committed page.
                $outside = $client->call($method, $url, $requestHeaders, $params, followRedirects: false);
                $this->assertSame(200, $outside['headers']['status-code']);
                $this->assertSame('hit', $outside['headers']['x-appwrite-cache'] ?? null);
                $this->assertSame($warm['body'], $outside['body']);
            }
        }
    }

    public function testPhpFinishesStagedCounterChangesFromBothRuntimes(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $rows = $this->rows([['key' => 'balance', 'type' => 'integer', 'required' => true]]);
        $documents = \str_replace(['/tablesdb/', '/tables/', '/rows'], ['/databases/', '/collections/', '/documents'], $rows);
        foreach (['credit', 'debit'] as $rowId) {
            $created = $this->php->call(Client::METHOD_POST, $rows, $headers, ['rowId' => $rowId, 'data' => ['balance' => 10]]);
            $this->assertSame(201, $created['headers']['status-code']);
        }

        $expected = [];
        foreach (['rollback' => $this->php, 'commit' => $this->rust] as $finish => $writer) {
            $id = $this->startTransaction($headers);
            $tx = ['transactionId' => $id];
            $changes = [
                ["$documents/credit/balance/increment", ['value' => '3', 'max' => 13], 'credit', 13],
                ["$rows/debit/balance/decrement", ['value' => 2, 'min' => 8], 'debit', 8],
            ];
            $answers = [];
            foreach ($changes as [$path, $params, $rowId, $balance]) {
                $reply = $writer->call(Client::METHOD_PATCH, $path, $headers + ['x-appwrite-fallback' => '1'], $tx + $params, followRedirects: false);
                $this->assertSame(200, $reply['headers']['status-code']);
                $answers[] = $reply['body'];
                $stored = $this->php->call(Client::METHOD_GET, "$rows/$rowId", $headers);
                $this->assertSame(10, $stored['body']['balance']);
                $staged = $this->php->call(Client::METHOD_GET, "$rows/$rowId", $headers, $tx);
                $this->assertSame($balance, $staged['body']['balance']);
            }
            $transaction = $this->php->call(Client::METHOD_GET, "/tablesdb/transactions/$id", $headers);
            $this->assertSame(2, $transaction['body']['operations']);
            $finished = $this->php->call(Client::METHOD_PATCH, "/tablesdb/transactions/$id", $headers, [$finish => true]);
            $this->assertSame(200, $finished['headers']['status-code']);
            foreach ($changes as [, , $rowId, $balance]) {
                $stored = $this->php->call(Client::METHOD_GET, "$rows/$rowId", $headers);
                $this->assertSame($finish === 'commit' ? $balance : 10, $stored['body']['balance']);
            }
            if ($finish === 'rollback') {
                $expected = $answers;
            } else {
                $this->assertSame($expected, $answers);
            }
        }

        // Stage identical operations on separate rows and commit directly on each runtime.
        // The upsert targets an existing row and leaves its permissions unchanged.
        foreach (['left' => $this->php, 'right' => $this->rust] as $rowId => $finisher) {
            $created = $this->php->call(Client::METHOD_POST, $rows, $headers, ['rowId' => $rowId, 'data' => ['balance' => 10]]);
            $this->assertSame(201, $created['headers']['status-code']);
            $id = $this->startTransaction($headers);
            $tx = ['transactionId' => $id];
            $upsert = $this->php->call(Client::METHOD_PUT, "$rows/$rowId", $headers, $tx + ['data' => ['balance' => 20]]);
            $this->assertSame(201, $upsert['headers']['status-code']);
            $direct = $headers + ['x-appwrite-fallback' => '1'];
            $added = $this->rust->call(Client::METHOD_PATCH, "$documents/$rowId/balance/increment", $direct, $tx + ['value' => 3, 'max' => 23], followRedirects: false);
            $this->assertSame(200, $added['headers']['status-code']);
            $subtracted = $this->rust->call(Client::METHOD_PATCH, "$rows/$rowId/balance/decrement", $direct, $tx + ['value' => 2, 'min' => 21], followRedirects: false);
            $this->assertSame(200, $subtracted['headers']['status-code']);
            $before = $this->php->call(Client::METHOD_GET, "$rows/$rowId", $headers);
            $this->assertSame(10, $before['body']['balance']);
            $finished = $finisher->call(Client::METHOD_PATCH, "/tablesdb/transactions/$id", $direct, ['commit' => true], followRedirects: false);
            $this->assertSame(200, $finished['headers']['status-code']);
            $this->assertSame('committed', $finished['body']['status']);
            $this->assertSame(3, $finished['body']['operations']);
            $stored = $this->php->call(Client::METHOD_GET, "$rows/$rowId", $headers);
            $this->assertSame(21, $stored['body']['balance']);
        }
    }

    public function testTransactionListBeyondQueryValueLimit(): void
    {
        $key = $this->headers + $this->getHeaders();
        $path = $this->rows([['key' => 'position', 'type' => 'integer', 'required' => true]]);
        $id = $this->startTransaction($key);
        $total = APP_DATABASE_QUERY_MAX_VALUES + 1;
        $rows = \array_map(static fn (int $i): array => ['$id' => "book$i", 'position' => $i], \range(1, $total));

        try {
            foreach (\array_chunk($rows, \min(APP_LIMIT_DATABASE_BATCH, APP_DATABASE_QUERY_MAX_VALUES)) as $batch) {
                $staged = $this->php->call(Client::METHOD_POST, $path, $key, ['transactionId' => $id, 'rows' => $batch]);
                $this->assertSame(200, $staged['headers']['status-code']);
                $this->assertSame(\count($batch), $staged['body']['total']);
            }

            $params = ['transactionId' => $id, 'queries' => [
                Query::orderAsc('position')->toString(),
                Query::offset($total - 2)->toString(),
                Query::limit(2)->toString(),
            ]];
            $expected = \array_column(\array_slice($rows, -2), '$id');
            foreach (['php' => $this->php, 'rust' => $this->rust] as $runtime => $client) {
                $page = $client->call(Client::METHOD_GET, $path, $key + ['x-appwrite-fallback' => '1'], $params, followRedirects: false);
                $this->assertSame(200, $page['headers']['status-code'], $runtime);
                $this->assertSame($total, $page['body']['total'], $runtime);
                $this->assertSame($expected, \array_column($page['body']['rows'], '$id'), $runtime);
            }
        } finally {
            $finish = $this->php->call(Client::METHOD_PATCH, "/tablesdb/transactions/{$id}", $key, ['rollback' => true]);
            $this->assertSame(200, $finish['headers']['status-code']);
        }
    }

    private function rows(array $attributes, ?string $database = null): string
    {
        $key = $this->headers + $this->getHeaders();
        $database ??= Id::unique();
        $created = $this->php->call(Client::METHOD_POST, '/databases', $key, ['databaseId' => $database, 'name' => 'Transactions']);
        $this->assertSame(201, $created['headers']['status-code']);

        $table = $this->php->call(Client::METHOD_POST, "/databases/$database/collections", $key, [
            'collectionId' => 'books',
            'name' => 'Books',
            'permissions' => [Permission::read(Role::users()), Permission::write(Role::users())],
            'attributes' => $attributes,
        ]);
        $this->assertSame(201, $table['headers']['status-code'], $table['body']['message'] ?? '');

        return "/tablesdb/$database/tables/books/rows";
    }

    private function startTransaction(array $headers): string
    {
        $started = $this->php->call(Client::METHOD_POST, '/tablesdb/transactions', $headers, ['ttl' => 120]);
        $this->assertSame(201, $started['headers']['status-code']);

        return $started['body']['$id'];
    }

    private function assertRowView(string $path, array $headers, array $params, ?array $expected): array
    {
        $reference = $this->php->call(Client::METHOD_GET, $path, $headers, $params, followRedirects: false);
        // A refusal must fail the comparison instead of forwarding the request back to PHP.
        $actual = $this->rust->call(Client::METHOD_GET, $path, $headers + ['x-appwrite-fallback' => '1'], $params, followRedirects: false);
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
}
