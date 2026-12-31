<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Extend\Exception;
use Appwrite\OpenSSL\OpenSSL;
use PDO;
use PHPUnit\Framework\AssertionFailedError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ApiLegacy;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\SchemaPolling;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Support\Databases\ConcurrentRowWrites;
use Tests\E2E\Traits\DatabasesUrlHelpers;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Cache\Codec\Igbinary;
use Utopia\Cache\Codec\MessagePack;
use Utopia\Database\Adapter\MariaDB;
use Utopia\Database\Adapter\MySQL;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Operator;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\System\System;

final class DatabasesCustomServerTest extends Scope
{
    // ACID and transaction permission tests need a user session; they run in the CustomClient class.
    use DatabasesBase {
        testAtomicity as private;
        testConsistency as private;
        testIsolation as private;
        testDurability as private;
        testCollectionCreatePermissionDenied as private;
        testCollectionUpdatePermissionDenied as private;
        testCommitAuthorizationFailureResetsStatus as private;
        testCollectionDeletePermissionDenied as private;
        testDocumentLevelUpdatePermissionGranted as private;
        testDocumentLevelDeletePermissionGranted as private;
        testCannotSetUnauthorizedRolePermissions as private;
        testCannotStageUnauthorizedAggregatePermissions as private;
        testStagingExpandsAggregatePermissionsForPrivilegedCallers as private;
        testStagingExpandsAggregatePermissionsForBulkCreate as private;
        testStagingExpandsAggregatePermissionsForBulkUpsert as private;
        testStagingExpandsAggregatePermissionsForBulkUpdate as private;
        testStagingRejectsScalarPermissions as private;
        testCannotSetUnauthorizedRelatedPermissions as private;
        testCannotRecreateRelatedWithUnauthorizedPermissions as private;
        testCannotStageUnauthorizedRelatedPermissionsOnUpdate as private;
        testSuccessfulStagingWithProperPermissions as private;
        testRecordRouteStagesOnlyPermittedCreate as private;
        testRecordRouteStagesOnlyPermittedUpdate as private;
        testStagingALinkByIdChecksRelatedRecordPermissions as private;
        testStagingAManyToOneLinkNeedsOnlyReadOnTheLinkedRecord as private;
        testCannotUpdateNonExistentDocument as private;
        testCannotDeleteNonExistentDocument as private;
        testCanUpdateDocumentCreatedInPreviousBatch as private;
        testUserCannotReadAnotherUsersTransaction as private;
        testUserCannotListAnotherUsersTransactions as private;
        testUserCannotUpdateAnotherUsersTransaction as private;
        testUserCannotDeleteAnotherUsersTransaction as private;
        testUserCannotAddOperationsToAnotherUsersTransaction as private;
        testUserCannotReadAnotherUsersStagedDocuments as private;
        testUserCannotStageRecordsInAnotherUsersTransaction as private;
        testUserCannotStageBulkOperations as private;
        testAuthenticatedUserCanListTheirOwnTransactions as private;
        testAuthenticatedUserCanDeleteTheirOwnTransaction as private;
    }
    use ProjectCustom;
    use SideServer;
    use ApiLegacy;
    use ConcurrentRowWrites;
    use DatabasesUrlHelpers;
    use SchemaPolling;

    public function testListDocumentsRejectsInvalidLegacyQueryType(): void
    {
        $response = $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl('database', 'collection') . '?queries=invalid',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.7.4',
            ], $this->getHeaders())
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);
    }

    public function testListDocumentsPaginatesByCursorForLegacyResponseFormats(): void
    {
        $data = $this->setupDocuments();
        $ids = $data['documentIds'];

        $base = $this->listDocumentsAs('1.9.0', $data, [
            Query::equal('$id', $ids)->toString(),
        ]);

        $this->assertSame(200, $base['headers']['status-code'], \json_encode($base['body']));
        $ordered = \array_column($base['body']['documents'], '$id');
        $this->assertCount(3, $ordered);

        $quotedIds = \implode(', ', \array_map(fn (string $id): string => '"' . $id . '"', $ids));

        $requests = [
            '1.7.0' => [
                Query::equal('$id', $ids)->toString(),
                '{"method":"cursorAfter","values":["' . $ordered[0] . '"]}',
            ],
            '1.5.0' => [
                Query::equal('$id', $ids)->toString(),
                '{"method":"cursorAfter","values":["' . $ordered[0] . '"]}',
            ],
            '1.4.0' => [
                'equal("$id", [' . $quotedIds . '])',
                'cursorAfter("' . $ordered[0] . '")',
            ],
        ];

        foreach ($requests as $format => $queries) {
            $documents = $this->listDocumentsAs($format, $data, $queries);

            $this->assertSame(200, $documents['headers']['status-code'], $format . ': ' . \json_encode($documents['body']));
            $this->assertSame(\array_slice($ordered, 1), \array_column($documents['body']['documents'], '$id'), $format);
        }

        $documents = $this->listDocumentsAs('1.7.0', $data, [
            Query::equal('$id', $ids)->toString(),
            '{"method":"cursorBefore","values":["' . $ordered[2] . '"]}',
        ]);

        $this->assertSame(200, $documents['headers']['status-code'], \json_encode($documents['body']));
        $this->assertSame(\array_slice($ordered, 0, 2), \array_column($documents['body']['documents'], '$id'));
    }

    public function testListDocumentsRejectsUnknownLegacyQueryMethod(): void
    {
        $data = $this->setupDocuments();

        $documents = $this->listDocumentsAs('1.4.0', $data, ['bogus("title", "x")']);

        $this->assertSame(400, $documents['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_QUERY_INVALID, $documents['body']['type']);
        $this->assertStringContainsString('Invalid query method: bogus', (string) $documents['body']['message']);
        $this->assertStringNotContainsString('enum', (string) $documents['body']['message']);
    }

    /**
     * @param array<string, mixed> $data
     * @param array<string> $queries
     * @return array<string, mixed>
     */
    private function listDocumentsAs(string $format, array $data, array $queries): array
    {
        return $this->client->call(
            Client::METHOD_GET,
            $this->getRecordUrl($data['databaseId'], $data['moviesId']),
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => $format,
            ], $this->getHeaders()),
            ['queries' => $queries]
        );
    }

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
    #[Group('rustSqlReadback')]
    #[Group('mysqlWriteReadback')]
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
    #[Group('rustSqlReadback')]
    #[Group('mysqlWriteReadback')]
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
    #[Group('rustSqlReadback')]
    #[Group('mysqlWriteReadback')]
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
            'floatExact' => ['amount', 1.25, ['value' => 0.125, $bound => 1.25 + 0.125 * $sign], 1.25 + 0.125 * $sign],
            'floatPast' => ['amount', 1.25, ['value' => 0.25, $bound => 1.25 + 0.125 * $sign], $limit],
            'fractionalExact' => ['count32', 10, ['value' => 2, $bound => 10 + 2.5 * $sign], 10 + 2 * $sign],
            'fractionalPast' => ['count32', 10, ['value' => 3, $bound => 10 + 2.5 * $sign], $limit],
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
                $values[] = $result['body']['message'];
            } else {
                $values[] = $result['body'][$column];
            }
        }
        sort($values);
        return $values;
    }

    #[Group('arithmeticReadback')]
    #[Group('rustSqlReadback')]
    #[Group('mysqlWriteReadback')]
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
    #[Group('rustSqlReadback')]
    #[Group('mysqlWriteReadback')]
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
    #[Group('rustSqlReadback')]
    #[Group('mysqlWriteReadback')]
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
            $matches = $expected === $this->plaintext($stored, $table);
            $this->assertTrue($matches, "$table/r10 unpadded fixture");
        }

        // PHP can re-encrypt with a fresh IV and padding. Compare authenticated
        // plaintext even when the PATCH response cannot decode the old value.
        $write('PATCH', '/r10', ['data' => ['label' => 'changed']], 200);
        $db = $this->writer();
        foreach ([$a, $b] as $table) {
            $row = $db->query("SELECT label, secret FROM $table WHERE _uid = 'r10'")->fetch();
            $this->assertSame('changed', $row['label']);
            $matches = $expected === $this->plaintext($row['secret'], $table);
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
     * @param string $table the row's table, `_{projectInternalId}_{collection}`
     */
    private function plaintext(?string $value, string $table): ?string
    {
        if ($value === null) {
            return null;
        }
        $box = json_decode($value, true, flags: JSON_THROW_ON_ERROR);
        // PHP and the Rust API write with the project's key; a value stored before is under the server key
        if (array_key_exists('key', $box)) {
            [$project, $collection] = explode('_', substr($table, 1), 2);
            return (new Cipher(new Keys($this->platform(), new Env())))->decrypt($box, $project, $collection, 'secret');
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
                $matches = $secrets[$id] === $this->plaintext($row['secret'], $table);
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

    private Client $php;

    private Client $rust;

    private function setUpTransactionReadsRust(): void
    {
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

    #[Group('rustReads')]
    public function testCreateTransactionsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testTransactionListsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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
    #[Group('rustReads')]
    public function testTransactionReadsAfterPhpStagesRowChanges(string $finish): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testCreateItemsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testStageCreateWithoutChangingRelationships(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testGetItemsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testStageOperationsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testUpdateItemsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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
                $cloudRust = $writer === $this->rust && System::getEnv('_APP_EDITION', 'self-hosted') === 'cloud';
                if ($cloudRust) {
                    // Cloud declines encoded operators. Check the original row before a plain update.
                    $this->assertSame(405, $updated['headers']['status-code']);
                    $this->assertSame('operator', $updated['headers']['x-appwrite-unported-reason'] ?? null);
                    $unchanged = $this->php->call(Client::METHOD_GET, $url, $key);
                    $this->assertSame(200, $unchanged['headers']['status-code']);
                    $this->assertSame(3, $unchanged['body']['position']);
                    $this->assertSame($seed['body']['$permissions'], $unchanged['body']['$permissions']);
                    $updated = $writer->call(Client::METHOD_PATCH, $url, $headers, ['data' => ['position' => 5]], followRedirects: false);
                }
                $this->assertSame(200, $updated['headers']['status-code']);
                $this->assertSame(5, $updated['body']['position']);
                $this->assertSame($seed['body']['$permissions'], $updated['body']['$permissions']);

                $changed = $writer->call(Client::METHOD_PATCH, $url, $headers, ['permissions' => $permissions], followRedirects: false);
                $this->assertSame(200, $changed['headers']['status-code']);
                $this->assertSame($permissions, $changed['body']['$permissions']);
                $this->assertSame(5, $changed['body']['position']);

                $empty = $writer->call(Client::METHOD_PATCH, $url, $headers, [], followRedirects: false);
                if ($cloudRust) {
                    $this->assertSame(405, $empty['headers']['status-code']);
                    $this->assertSame('writeShape', $empty['headers']['x-appwrite-unported-reason'] ?? null);
                } else {
                    $this->assertSame(400, $empty['headers']['status-code']);
                    $this->assertSame($path === $rows ? 'row_missing_payload' : 'document_missing_payload', $empty['body']['type']);
                }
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

        $runtimes = [[$this->php, $key], [$this->rust, $key + ['x-appwrite-fallback' => '1']]];
        foreach (['/databases', '/tablesdb'] as $path) {
            foreach ($runtimes as [$writer, $headers]) {
                $id = Id::unique();
                $created = $this->php->call(Client::METHOD_POST, $path, $key, ['databaseId' => $id, 'name' => 'Removable']);
                $this->assertSame(201, $created['headers']['status-code']);
                $deleted = $writer->call(Client::METHOD_DELETE, "$path/$id", $headers, followRedirects: false);
                $this->assertSame(204, $deleted['headers']['status-code']);
                foreach ($runtimes as [$reader, $credentials]) {
                    $gone = $reader->call(Client::METHOD_GET, "$path/$id", $credentials, followRedirects: false);
                    $this->assertSame(404, $gone['headers']['status-code']);
                    $this->assertSame('database_not_found', $gone['body']['type']);
                }
            }
        }
    }

    #[Group('rustReads')]
    public function testStageCounterOperationsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testStageUpsertsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testStageBulkOperationsAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testEmptyBulkFiltersMatchOnlyRowsStagedSoFar(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testMixedBatchFallsBackBeforeStagingAcrossBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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
            // Only the CE gateway sends this operations route to Rust.
            if (System::getEnv('_APP_EDITION', 'self-hosted') !== 'cloud') {
                $this->assertSame('rust', $routed['headers']['x-appwrite-backend'] ?? null);
            }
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

    #[Group('rustReads')]
    public function testPostedQueriesReadStagedChangesOnBothApis(): void
    {
        $this->setUpTransactionReadsRust();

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

    #[Group('rustReads')]
    public function testPhpFinishesStagedCounterChangesFromBothRuntimes(): void
    {
        $this->setUpTransactionReadsRust();

        $headers = $this->headers + $this->getHeaders();
        $rows = $this->rows([['key' => 'balance', 'type' => 'integer', 'required' => true]]);
        $documents = \str_replace(['/tablesdb/', '/tables/', '/rows'], ['/databases/', '/collections/', '/documents'], $rows);
        foreach (['credit', 'debit'] as $rowId) {
            $created = $this->php->call(Client::METHOD_POST, $rows, $headers, ['rowId' => $rowId, 'data' => ['balance' => 10]]);
            $this->assertSame(201, $created['headers']['status-code']);
        }

        $cloud = System::getEnv('_APP_EDITION', 'self-hosted') === 'cloud';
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
                if ($cloud && $writer === $this->rust) {
                    // A refused numeric PATCH must leave the transaction and both row views untouched.
                    $this->assertSame(405, $reply['headers']['status-code']);
                    $this->assertSame('transaction', $reply['headers']['x-appwrite-unported-reason'] ?? null);
                    $this->assertRowView("$rows/$rowId", $headers, [], ['balance' => 10]);
                    $this->assertRowView("$rows/$rowId", $headers, $tx, ['balance' => 10]);
                    $pending = $this->php->call(Client::METHOD_GET, "/tablesdb/transactions/$id", $headers);
                    $this->assertSame(200, $pending['headers']['status-code']);
                    $this->assertSame(0, $pending['body']['operations']);
                    continue;
                }
                $this->assertSame(200, $reply['headers']['status-code']);
                $answers[] = $reply['body'];
                $stored = $this->php->call(Client::METHOD_GET, "$rows/$rowId", $headers);
                $this->assertSame(10, $stored['body']['balance']);
                $staged = $this->php->call(Client::METHOD_GET, "$rows/$rowId", $headers, $tx);
                $this->assertSame($balance, $staged['body']['balance']);
            }
            $transaction = $this->php->call(Client::METHOD_GET, "/tablesdb/transactions/$id", $headers);
            if ($cloud && $writer === $this->rust) {
                $this->assertSame(0, $transaction['body']['operations']);
                $rolledBack = $this->php->call(Client::METHOD_PATCH, "/tablesdb/transactions/$id", $headers, ['rollback' => true]);
                $this->assertSame(200, $rolledBack['headers']['status-code']);
                continue;
            }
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
            // Cloud stages counters through PHP. Both runtimes must still commit the same three operations.
            $counterWriter = $cloud ? $this->php : $this->rust;
            $added = $counterWriter->call(Client::METHOD_PATCH, "$documents/$rowId/balance/increment", $direct, $tx + ['value' => 3, 'max' => 23], followRedirects: false);
            $this->assertSame(200, $added['headers']['status-code']);
            $subtracted = $counterWriter->call(Client::METHOD_PATCH, "$rows/$rowId/balance/decrement", $direct, $tx + ['value' => 2, 'min' => 21], followRedirects: false);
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

    #[Group('rustReads')]
    public function testTransactionListBeyondQueryValueLimit(): void
    {
        $this->setUpTransactionReadsRust();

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
    #[Group('rustSqlReadback')]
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
    #[Group('rustSqlReadback')]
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
    #[Group('rustSqlReadback')]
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

    public static function linkedWrites(): \Iterator
    {
        $id = 'child';
        $nested = ['$id' => 'child', 'title' => 'sent'];
        yield 'one-to-one, create by ID' => ['oneToOne', 'POST', $id, 'seed'];
        yield 'one-to-one, create nested' => ['oneToOne', 'POST', $nested, 'sent'];
        yield 'one-to-one, update by ID' => ['oneToOne', 'PATCH', $id, 'seed'];
        yield 'one-to-one, update nested' => ['oneToOne', 'PATCH', $nested, 'sent'];
        yield 'one-to-many, create by ID' => ['oneToMany', 'POST', [$id], 'seed'];
        yield 'one-to-many, create nested' => ['oneToMany', 'POST', [$nested], 'sent'];
        yield 'one-to-many, update by ID' => ['oneToMany', 'PATCH', [$id], 'seed'];
        yield 'one-to-many, update nested' => ['oneToMany', 'PATCH', [$nested], 'sent'];
        yield 'many-to-one, create by ID' => ['manyToOne', 'POST', [$id], 'seed'];
        yield 'many-to-one, create nested' => ['manyToOne', 'POST', [$nested], 'sent'];
        yield 'many-to-one, update by ID' => ['manyToOne', 'PATCH', [$id], 'seed'];
        yield 'many-to-one, update nested' => ['manyToOne', 'PATCH', [$nested], 'sent'];
    }

    /** @param string|array<mixed> $link */
    #[DataProvider('linkedWrites')]
    #[Group('rustSqlReadback')]
    public function testLinkingADocumentKeepsAConcurrentWriteToIt(string $type, string $method, string|array $link, string $title): void
    {
        if (!in_array(System::getEnv('_APP_DB_ADAPTER'), ['mariadb', 'mysql', 'postgresql'], true)) {
            $this->markTestSkipped('Requires a PostgreSQL, MySQL or MariaDB writer');
        }
        if (System::getEnv('_APP_DATABASE_SHARED_TABLES', '') !== '') {
            $this->markTestSkipped('Requires dedicated tables');
        }

        $php = (new Client())->setEndpoint('http://appwrite/v1');
        $headers = [
            'host' => parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            ...$this->getHeaders(),
        ];
        $database = Id::unique();
        $created = $php->call('POST', '/databases', $headers, ['databaseId' => $database, 'name' => 'Links']);
        $this->assertSame(201, $created['headers']['status-code']);
        $path = "/databases/$database/collections";
        foreach (['parents' => ['name'], 'children' => ['title', 'note']] as $collection => $keys) {
            $created = $php->call('POST', $path, $headers, [
                'collectionId' => $collection,
                'name' => $collection,
                'attributes' => array_map(static fn (string $key): array => ['key' => $key, 'type' => 'varchar', 'size' => 16], $keys),
            ]);
            $this->assertSame(201, $created['headers']['status-code']);
        }
        // Many children to one parent is declared on the children, so the parent's write takes the other side's path.
        [$from, $to, $key, $twoWayKey] = $type === 'manyToOne'
            ? ['children', 'parents', 'parent', 'link']
            : ['parents', 'children', 'link', 'parent'];
        $relationship = $php->call('POST', "$path/$from/attributes/relationship", $headers, [
            'relatedCollectionId' => $to, 'type' => $type, 'key' => $key, 'twoWay' => true, 'twoWayKey' => $twoWayKey,
        ]);
        $this->assertSame(202, $relationship['headers']['status-code']);
        $this->assertEventually(function () use ($php, $path, $headers): void {
            $read = $php->call('GET', "$path/parents/attributes/link", $headers);
            $this->assertSame('available', $read['body']['status'] ?? null);
        }, 60000, 250);
        foreach (['parents' => ['parent', ['name' => 'seed']], 'children' => ['child', ['title' => 'seed', 'note' => 'seed']]] as $collection => [$id, $data]) {
            $seed = $php->call('POST', "$path/$collection/documents", $headers, ['documentId' => $id, 'data' => $data]);
            $this->assertSame(201, $seed['headers']['status-code']);
        }

        [$db, $transactions] = $this->transactionTables($headers['x-appwrite-project']);
        $prefix = substr($transactions, 0, -strlen('_transactions'));
        $sequence = function (string $table, string $id) use ($db): int {
            $query = $db->prepare("SELECT _id FROM $table WHERE _uid = ?");
            $query->execute([$id]);
            $found = $query->fetchColumn();
            $this->assertIsInt($found, $table);
            return $found;
        };
        $container = "{$prefix}_database_" . $sequence("{$prefix}_databases", $database);
        $children = "{$container}_collection_" . $sequence($container, 'children');
        // Table name alone: servers quote it their own way in the statements they report.
        $name = substr($children, (int) strrpos($children, '.') + (str_contains($children, '.') ? 1 : 0));
        $postgres = $db->getAttribute(PDO::ATTR_DRIVER_NAME) === 'pgsql';
        $waiting = $db->prepare($postgres
            ? "SELECT COUNT(*) FROM pg_stat_activity WHERE pid <> pg_backend_pid() AND wait_event_type = 'Lock' AND POSITION(? IN query) > 0"
            : "SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID <> CONNECTION_ID() AND LOCATE(?, INFO) > 0
                AND (INFO LIKE '%FOR UPDATE%' OR INFO LIKE 'UPDATE %')");

        // Another writer holds the child while the request, which already read it, waits for the row.
        $id = $method === 'POST' ? 'new' : 'parent';
        $body = ['data' => ['name' => 'linked', 'link' => $link]] + ($method === 'POST' ? ['documentId' => $id] : []);
        $url = "$path/parents/documents" . ($method === 'POST' ? '' : "/$id");
        $db->beginTransaction();
        try {
            $this->assertSame(1, $db->exec("UPDATE $children SET note = 'newer' WHERE _uid = 'child'"));
            $deadline = microtime(true) + 10;
            [$response] = $this->client->callConcurrently([[$method, $url, $headers, $body, $php->getEndpoint()]], onProgress: function () use ($db, $postgres, $waiting, $name, $deadline): void {
                if (!$db->inTransaction()) {
                    return;
                }
                if ($postgres) {
                    // A transaction keeps the first activity it read until this drops it.
                    $db->exec('SELECT pg_stat_clear_snapshot()');
                }
                $waiting->execute([$name]);
                if ($waiting->fetchColumn() > 0) {
                    $db->commit();
                } elseif (microtime(true) >= $deadline) {
                    $this->fail('The request must wait for the linked document');
                }
            });
            $this->assertFalse($db->inTransaction(), 'The request finished without waiting for the linked document');
        } finally {
            if ($db->inTransaction()) {
                $db->rollBack();
            }
        }
        $this->assertSame($method === 'POST' ? 201 : 200, $response['headers']['status-code'], $response['body']['message'] ?? '');

        $stored = $db->query("SELECT title, note, parent FROM $children WHERE _uid = 'child'")->fetch(PDO::FETCH_ASSOC);
        $this->assertSame(['title' => $title, 'note' => 'newer', 'parent' => $id], $stored, 'The link must not undo the other write');
        $read = $php->call('GET', "$path/children/documents/child", $headers);
        $this->assertSame([$title, 'newer'], [$read['body']['title'], $read['body']['note']]);
    }

    /**
     * @return array<string, string>
     */
    private function families(): array
    {
        return [
            'legacy' => '/databases/transactions',
            'tablesdb' => '/tablesdb/transactions',
            'documentsdb' => '/documentsdb/transactions',
            'vectorsdb' => '/vectorsdb/transactions',
        ];
    }

    /**
     * Legacy Databases and TablesDB are the same product either side of a
     * rename, so each path serves both. DocumentsDB and VectorsDB stay on
     * the family that created the transaction.
     *
     * @return list<string>
     */
    private function visibleOn(string $family): array
    {
        return match ($family) {
            'legacy', 'tablesdb' => ['legacy', 'tablesdb'],
            default => [$family],
        };
    }

    /**
     * @return array<string, string>
     */
    private function requestHeaders(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    /**
     * @return array<string, mixed>
     */
    private function operationPayload(string $family): array
    {
        $containerKey = $family === 'tablesdb' ? 'tableId' : 'collectionId';
        $recordKey = $family === 'tablesdb' ? 'rowId' : 'documentId';

        return [
            'action' => 'create',
            'databaseId' => 'familyDb',
            $containerKey => 'familyContainer',
            $recordKey => 'familyRecord',
            'data' => ['name' => 'family'],
        ];
    }

    public function testListAndGetStayOnCreatingFamily(): void
    {
        $headers = $this->requestHeaders();
        $created = [];

        foreach ($this->families() as $family => $path) {
            $response = $this->client->call(Client::METHOD_POST, $path, $headers);
            $this->assertSame(201, $response['headers']['status-code'], $family);
            $created[$family] = $response['body']['$id'];
        }

        foreach ($this->families() as $family => $path) {
            // Earlier tests can fill the first page. Include all four IDs to check both visibility and isolation.
            $list = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::equal('$id', \array_values($created))->toString()],
            ]);
            $this->assertSame(200, $list['headers']['status-code'], $family);

            $ids = \array_column($list['body']['transactions'], '$id');
            $visible = $this->visibleOn($family);

            foreach ($created as $source => $id) {
                if (\in_array($source, $visible, true)) {
                    $this->assertContains($id, $ids, "{$source} should be listed on {$family}");
                } else {
                    $this->assertNotContains($id, $ids, "{$source} should not be listed on {$family}");
                }
            }
        }

        foreach ($this->families() as $family => $path) {
            foreach ($created as $source => $id) {
                $get = $this->client->call(Client::METHOD_GET, $path . '/' . $id, $headers);
                $visible = \in_array($source, $this->visibleOn($family), true);

                if ($visible) {
                    $this->assertSame(200, $get['headers']['status-code'], "get {$source} on {$family}");
                    $this->assertSame($id, $get['body']['$id']);
                    $this->assertSame('pending', $get['body']['status']);
                } else {
                    $this->assertSame(404, $get['headers']['status-code'], "get {$source} on {$family}");
                    $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $get['body']['type']);
                }
            }
        }
    }

    public function testUpdateDeleteAndOperationsStayOnCreatingFamily(): void
    {
        $headers = $this->requestHeaders();
        $families = $this->families();

        $vectorsdb = $this->client->call(Client::METHOD_POST, $families['vectorsdb'], $headers);
        $this->assertSame(201, $vectorsdb['headers']['status-code']);
        $vectorsdbId = $vectorsdb['body']['$id'];

        $commitOnTables = $this->client->call(Client::METHOD_PATCH, $families['tablesdb'] . '/' . $vectorsdbId, $headers, [
            'commit' => true,
        ]);
        $this->assertSame(404, $commitOnTables['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $commitOnTables['body']['type']);

        $stillPending = $this->client->call(Client::METHOD_GET, $families['vectorsdb'] . '/' . $vectorsdbId, $headers);
        $this->assertSame(200, $stillPending['headers']['status-code']);
        $this->assertSame('pending', $stillPending['body']['status']);

        $rollbackOnFamily = $this->client->call(Client::METHOD_PATCH, $families['vectorsdb'] . '/' . $vectorsdbId, $headers, [
            'rollback' => true,
        ]);
        $this->assertSame(200, $rollbackOnFamily['headers']['status-code']);
        $this->assertSame('rolled_back', $rollbackOnFamily['body']['status']);

        $tablesdb = $this->client->call(Client::METHOD_POST, $families['tablesdb'], $headers);
        $this->assertSame(201, $tablesdb['headers']['status-code']);
        $tablesdbId = $tablesdb['body']['$id'];

        $commitOnVectors = $this->client->call(Client::METHOD_PATCH, $families['vectorsdb'] . '/' . $tablesdbId, $headers, [
            'commit' => true,
        ]);
        $this->assertSame(404, $commitOnVectors['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $commitOnVectors['body']['type']);

        [$tableDatabaseId, $tableId] = $this->createTablesCollection();
        $stagedOnTables = $this->client->call(Client::METHOD_POST, $families['tablesdb'] . '/' . $tablesdbId . '/operations', $headers, [
            'operations' => [[
                'action' => 'create',
                'databaseId' => $tableDatabaseId,
                'tableId' => $tableId,
                'rowId' => 'staged',
                'data' => ['name' => 'staged', 'counter' => 1],
            ]],
        ]);
        $this->assertSame(201, $stagedOnTables['headers']['status-code']);

        $commitOnLegacy = $this->client->call(Client::METHOD_PATCH, $families['legacy'] . '/' . $tablesdbId, $headers, [
            'commit' => true,
        ]);
        $this->assertSame(200, $commitOnLegacy['headers']['status-code']);
        $this->assertSame('committed', $commitOnLegacy['body']['status']);

        $row = $this->client->call(Client::METHOD_GET, "/tablesdb/$tableDatabaseId/tables/$tableId/rows/staged", $headers);
        $this->assertSame(200, $row['headers']['status-code']);
        $this->assertSame('staged', $row['body']['name']);

        $documentsdb = $this->client->call(Client::METHOD_POST, $families['documentsdb'], $headers);
        $this->assertSame(201, $documentsdb['headers']['status-code']);
        $documentsdbId = $documentsdb['body']['$id'];

        $deleteOnTables = $this->client->call(Client::METHOD_DELETE, $families['tablesdb'] . '/' . $documentsdbId, $headers);
        $this->assertSame(404, $deleteOnTables['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $deleteOnTables['body']['type']);

        $stillThere = $this->client->call(Client::METHOD_GET, $families['documentsdb'] . '/' . $documentsdbId, $headers);
        $this->assertSame(200, $stillThere['headers']['status-code']);

        $deleteOnFamily = $this->client->call(Client::METHOD_DELETE, $families['documentsdb'] . '/' . $documentsdbId, $headers);
        $this->assertSame(204, $deleteOnFamily['headers']['status-code']);

        $gone = $this->client->call(Client::METHOD_GET, $families['documentsdb'] . '/' . $documentsdbId, $headers);
        $this->assertSame(404, $gone['headers']['status-code']);

        $legacy = $this->client->call(Client::METHOD_POST, $families['legacy'], $headers);
        $this->assertSame(201, $legacy['headers']['status-code']);
        $legacyId = $legacy['body']['$id'];

        $operationsOnVectors = $this->client->call(Client::METHOD_POST, $families['vectorsdb'] . '/' . $legacyId . '/operations', $headers, [
            'operations' => [$this->operationPayload('vectorsdb')],
        ]);
        $this->assertSame(404, $operationsOnVectors['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $operationsOnVectors['body']['type']);

        $operationsOnDocuments = $this->client->call(Client::METHOD_POST, $families['documentsdb'] . '/' . $legacyId . '/operations', $headers, [
            'operations' => [$this->operationPayload('documentsdb')],
        ]);
        $this->assertSame(404, $operationsOnDocuments['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $operationsOnDocuments['body']['type']);

        $getOnLegacy = $this->client->call(Client::METHOD_GET, $families['legacy'] . '/' . $legacyId, $headers);
        $this->assertSame(200, $getOnLegacy['headers']['status-code']);
        $this->assertSame(0, $getOnLegacy['body']['operations']);
    }

    public function testStagedDocumentAndRowWritesStayOnCreatingFamily(): void
    {
        $headers = $this->requestHeaders();
        $families = $this->families();

        $vectorsdb = $this->client->call(Client::METHOD_POST, $families['vectorsdb'], $headers);
        $this->assertSame(201, $vectorsdb['headers']['status-code']);
        $mismatchedId = $vectorsdb['body']['$id'];

        [$databaseId, $collectionId, $documentId] = $this->createLegacyCollection();
        [$tableDatabaseId, $tableId, $rowId] = $this->createTablesCollection();

        $documentCreate = $this->client->call(
            Client::METHOD_POST,
            '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents',
            $headers,
            [
                'documentId' => Id::unique(),
                'data' => ['name' => 'mismatch', 'counter' => 1],
                'transactionId' => $mismatchedId,
            ]
        );
        $this->assertSame(404, $documentCreate['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $documentCreate['body']['type']);

        $documentUpdate = $this->client->call(
            Client::METHOD_PATCH,
            '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $documentId,
            $headers,
            [
                'data' => ['name' => 'mismatch-update'],
                'transactionId' => $mismatchedId,
            ]
        );
        $this->assertSame(404, $documentUpdate['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $documentUpdate['body']['type']);

        $documentDelete = $this->client->call(
            Client::METHOD_DELETE,
            '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $documentId,
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $documentDelete['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $documentDelete['body']['type']);

        $documentIncrement = $this->client->call(
            Client::METHOD_PATCH,
            '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $documentId . '/counter/increment',
            $headers,
            [
                'value' => 1,
                'transactionId' => $mismatchedId,
            ]
        );
        $this->assertSame(404, $documentIncrement['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $documentIncrement['body']['type']);

        $rowCreate = $this->client->call(
            Client::METHOD_POST,
            '/tablesdb/' . $tableDatabaseId . '/tables/' . $tableId . '/rows',
            $headers,
            [
                'rowId' => Id::unique(),
                'data' => ['name' => 'mismatch', 'counter' => 1],
                'transactionId' => $mismatchedId,
            ]
        );
        $this->assertSame(404, $rowCreate['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $rowCreate['body']['type']);

        $rowUpdate = $this->client->call(
            Client::METHOD_PATCH,
            '/tablesdb/' . $tableDatabaseId . '/tables/' . $tableId . '/rows/' . $rowId,
            $headers,
            [
                'data' => ['name' => 'mismatch-update'],
                'transactionId' => $mismatchedId,
            ]
        );
        $this->assertSame(404, $rowUpdate['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $rowUpdate['body']['type']);

        $rowDelete = $this->client->call(
            Client::METHOD_DELETE,
            '/tablesdb/' . $tableDatabaseId . '/tables/' . $tableId . '/rows/' . $rowId,
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $rowDelete['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $rowDelete['body']['type']);

        $rowIncrement = $this->client->call(
            Client::METHOD_PATCH,
            '/tablesdb/' . $tableDatabaseId . '/tables/' . $tableId . '/rows/' . $rowId . '/counter/increment',
            $headers,
            [
                'value' => 1,
                'transactionId' => $mismatchedId,
            ]
        );
        $this->assertSame(404, $rowIncrement['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $rowIncrement['body']['type']);

        $stillPending = $this->client->call(Client::METHOD_GET, $families['vectorsdb'] . '/' . $mismatchedId, $headers);
        $this->assertSame(200, $stillPending['headers']['status-code']);
        $this->assertSame('pending', $stillPending['body']['status']);
        $this->assertSame(0, $stillPending['body']['operations']);
    }

    public function testDocumentAndRowReadsStayOnCreatingFamily(): void
    {
        $headers = $this->requestHeaders();
        $families = $this->families();

        $vectorsdb = $this->client->call(Client::METHOD_POST, $families['vectorsdb'], $headers);
        $this->assertSame(201, $vectorsdb['headers']['status-code']);
        $mismatchedId = $vectorsdb['body']['$id'];

        [$databaseId, $collectionId, $documentId] = $this->createLegacyCollection();
        [$tableDatabaseId, $tableId, $rowId] = $this->createTablesCollection();

        $documentGet = $this->client->call(
            Client::METHOD_GET,
            '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $documentId,
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $documentGet['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $documentGet['body']['type']);

        $documentList = $this->client->call(
            Client::METHOD_GET,
            '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents',
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $documentList['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $documentList['body']['type']);

        $documentQuery = $this->client->call(
            Client::METHOD_POST,
            '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/query',
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $documentQuery['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $documentQuery['body']['type']);

        $rowGet = $this->client->call(
            Client::METHOD_GET,
            '/tablesdb/' . $tableDatabaseId . '/tables/' . $tableId . '/rows/' . $rowId,
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $rowGet['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $rowGet['body']['type']);

        $rowList = $this->client->call(
            Client::METHOD_GET,
            '/tablesdb/' . $tableDatabaseId . '/tables/' . $tableId . '/rows',
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $rowList['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $rowList['body']['type']);

        $rowQuery = $this->client->call(
            Client::METHOD_POST,
            '/tablesdb/' . $tableDatabaseId . '/tables/' . $tableId . '/rows/query',
            $headers,
            ['transactionId' => $mismatchedId]
        );
        $this->assertSame(404, $rowQuery['headers']['status-code']);
        $this->assertSame(Exception::TRANSACTION_NOT_FOUND, $rowQuery['body']['type']);
    }

    /**
     * @return array{0: string, 1: string, 2: string}
     */
    private function createLegacyCollection(): array
    {
        return $this->createStagedSurface(
            databasePath: '/databases',
            containerPath: static fn (string $databaseId): string => '/databases/' . $databaseId . '/collections',
            schemaPath: static fn (string $databaseId, string $containerId, string $type): string => '/databases/' . $databaseId . '/collections/' . $containerId . '/attributes/' . $type,
            recordPath: static fn (string $databaseId, string $containerId): string => '/databases/' . $databaseId . '/collections/' . $containerId . '/documents',
            containerIdKey: 'collectionId',
            recordIdKey: 'documentId',
            schemaResource: 'attributes',
        );
    }

    /**
     * @return array{0: string, 1: string, 2: string}
     */
    private function createTablesCollection(): array
    {
        return $this->createStagedSurface(
            databasePath: '/tablesdb',
            containerPath: static fn (string $databaseId): string => '/tablesdb/' . $databaseId . '/tables',
            schemaPath: static fn (string $databaseId, string $containerId, string $type): string => '/tablesdb/' . $databaseId . '/tables/' . $containerId . '/columns/' . $type,
            recordPath: static fn (string $databaseId, string $containerId): string => '/tablesdb/' . $databaseId . '/tables/' . $containerId . '/rows',
            containerIdKey: 'tableId',
            recordIdKey: 'rowId',
            schemaResource: 'columns',
        );
    }

    /**
     * @param callable(string): string $containerPath
     * @param callable(string, string, string): string $schemaPath
     * @param callable(string, string): string $recordPath
     * @return array{0: string, 1: string, 2: string}
     */
    private function createStagedSurface(
        string $databasePath,
        callable $containerPath,
        callable $schemaPath,
        callable $recordPath,
        string $containerIdKey,
        string $recordIdKey,
        string $schemaResource,
    ): array {
        $headers = $this->requestHeaders();

        $database = $this->client->call(Client::METHOD_POST, $databasePath, $headers, [
            'databaseId' => Id::unique(),
            'name' => 'FamilyStageDB',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $container = $this->client->call(Client::METHOD_POST, $containerPath($databaseId), $headers, [
            $containerIdKey => Id::unique(),
            'name' => 'FamilyStageContainer',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertSame(201, $container['headers']['status-code']);
        $containerId = $container['body']['$id'];

        $string = $this->client->call(Client::METHOD_POST, $schemaPath($databaseId, $containerId, 'string'), $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);
        $this->assertSame(202, $string['headers']['status-code']);

        $integer = $this->client->call(Client::METHOD_POST, $schemaPath($databaseId, $containerId, 'integer'), $headers, [
            'key' => 'counter',
            'required' => false,
            'min' => 0,
            'max' => 10000,
        ]);
        $this->assertSame(202, $integer['headers']['status-code']);

        $this->assertEventually(function () use ($containerPath, $databaseId, $containerId, $schemaResource, $headers) {
            $response = $this->client->call(Client::METHOD_GET, $containerPath($databaseId) . '/' . $containerId, $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body'][$schemaResource] ?? []);

            foreach ($response['body'][$schemaResource] as $attribute) {
                $this->assertSame('available', $attribute['status'] ?? '');
            }
        });

        $record = $this->client->call(Client::METHOD_POST, $recordPath($databaseId, $containerId), $headers, [
            $recordIdKey => Id::unique(),
            'data' => [
                'name' => 'seed',
                'counter' => 1,
            ],
        ]);
        $this->assertSame(201, $record['headers']['status-code']);

        return [$databaseId, $containerId, $record['body']['$id']];
    }

    /**
     * Every column type the dedicated endpoints expose must also be creatable
     * inline on create table.
     */
    public function testCreateTableColumns(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Inline Columns',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'Modules',
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
            'columns' => [
                ['key' => 'title', 'type' => 'string', 'size' => 128, 'required' => true],
                ['key' => 'slug', 'type' => 'varchar', 'size' => 64],
                ['key' => 'modulePath', 'type' => 'text'],
                ['key' => 'summary', 'type' => 'mediumtext'],
                ['key' => 'archive', 'type' => 'longtext'],
                ['key' => 'email', 'type' => 'email'],
                ['key' => 'website', 'type' => 'url'],
                ['key' => 'address', 'type' => 'ip'],
                ['key' => 'status', 'type' => 'enum', 'elements' => ['on', 'off'], 'default' => 'on'],
            ],
            'indexes' => [
                ['key' => 'slug_unique', 'type' => 'unique', 'attributes' => ['slug']],
            ],
        ]);

        $this->assertEquals(201, $table['headers']['status-code']);
        $this->assertCount(9, $table['body']['columns']);
        $columnKeys = array_column($table['body']['columns'], 'key');
        sort($columnKeys);
        $this->assertEquals(
            ['address', 'archive', 'email', 'modulePath', 'slug', 'status', 'summary', 'title', 'website'],
            $columnKeys,
        );
        $this->assertCount(1, $table['body']['indexes']);
        $this->assertEquals('slug_unique', $table['body']['indexes'][0]['key']);
        $this->assertEquals('available', $table['body']['indexes'][0]['status']);
        $tableId = $table['body']['$id'];

        $columns = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns', $headers);

        $this->assertEquals(200, $columns['headers']['status-code']);
        $this->assertEquals(9, $columns['body']['total']);

        $byKey = [];
        foreach ($columns['body']['columns'] as $column) {
            $this->assertEquals('available', $column['status']);
            $byKey[$column['key']] = $column;
        }

        // Sizes must match the dedicated per-column endpoints. The fixed width
        // types do not expose a size, it is implied by the type.
        $this->assertEquals('string', $byKey['title']['type']);
        $this->assertEquals(128, $byKey['title']['size']);
        $this->assertEquals('varchar', $byKey['slug']['type']);
        $this->assertEquals(64, $byKey['slug']['size']);
        $this->assertEquals('text', $byKey['modulePath']['type']);
        $this->assertEquals('mediumtext', $byKey['summary']['type']);
        $this->assertEquals('longtext', $byKey['archive']['type']);

        // Format shorthands become a string of that format
        $this->assertEquals('string', $byKey['email']['type']);
        $this->assertEquals('email', $byKey['email']['format']);
        $this->assertEquals('string', $byKey['website']['type']);
        $this->assertEquals('url', $byKey['website']['format']);
        $this->assertEquals('string', $byKey['address']['type']);
        $this->assertEquals('ip', $byKey['address']['format']);
        $this->assertEquals('string', $byKey['status']['type']);
        $this->assertEquals('enum', $byKey['status']['format']);
        $this->assertEquals(['on', 'off'], $byKey['status']['elements']);
        $this->assertEquals('on', $byKey['status']['default']);

        // Longer than any of the sized string types allow, so it only fits if
        // the text column really got its 65535 default
        $modulePath = \str_repeat('src/Appwrite/Platform/Modules/Databases/', 200);

        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows', $headers, [
            'rowId' => Id::unique(),
            'data' => [
                'title' => 'Appwrite',
                'modulePath' => $modulePath,
                'email' => 'team@appwrite.io',
                'website' => 'https://appwrite.io',
                'address' => '127.0.0.1',
                'status' => 'off',
            ],
        ]);

        $this->assertEquals(201, $row['headers']['status-code']);
        $this->assertEquals($modulePath, $row['body']['modulePath']);
        $this->assertEquals('off', $row['body']['status']);
    }

    public function testBigIntColumnBoundOutOfRangeStatesTheInt64Range(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'BigInt Bounds',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'Counters',
        ]);
        $this->assertSame(201, $table['headers']['status-code']);

        $column = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $table['body']['$id'] . '/columns/bigint', $headers, [
            'key' => 'total',
            'required' => false,
            'max' => 1e19,
        ]);

        $this->assertSame(400, $column['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $column['body']['type']);
        $this->assertSame('Invalid `max` param: Value must be a valid signed 64-bit integer between -9,223,372,036,854,775,808 and 9,223,372,036,854,775,807 or null', $column['body']['message']);
    }

    public function testCreateTableUnsupportedColumnType(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Inline Columns Invalid',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'Invalid',
            'columns' => [
                ['key' => 'unknown', 'type' => 'blob'],
            ],
        ]);

        $this->assertEquals(400, $table['headers']['status-code']);
        $this->assertStringContainsString("Invalid type for attribute 'unknown': blob", (string) $table['body']['message']);
    }

    /**
     * A column created inline must not carry a filter Appwrite registers for its
     * own metadata, such as subQueryAttributes.
     */
    public function testCreateTableColumnInternalFiltersAreRefused(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Inline Column Filters',
        ]);

        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];
        $tableId = Id::unique();

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => $tableId,
            'name' => 'Internal Filters',
            'columns' => [
                ['key' => 'name', 'type' => 'string', 'size' => 128, 'filters' => ['subQueryAttributes']],
            ],
        ]);

        $this->assertSame(400, $table['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $table['body']['type']);
        $this->assertSame("Invalid filter for attribute 'name': subQueryAttributes", $table['body']['message']);

        $missing = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId, $headers);
        $this->assertSame(404, $missing['headers']['status-code']);

        $encrypted = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'Encrypted',
            'columns' => [
                ['key' => 'secret', 'type' => 'string', 'size' => APP_DATABASE_ENCRYPT_SIZE_MIN, 'filters' => ['encrypt']],
            ],
        ]);

        $this->assertSame(201, $encrypted['headers']['status-code']);

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $encrypted['body']['$id'] . '/columns/secret', $headers);

        $this->assertSame(200, $column['headers']['status-code']);
        $this->assertTrue($column['body']['encrypt']);
    }

    /**
     * Regression: the legacy `/v1/databases/transactions` read routes (Get, XList) are part
     * of the legacy Databases surface, so a key scoped with `documents.read` must be able to
     * read transactions it can create and commit via `documents.write`. They were mislabeled
     * `rows.read` (the TablesDB scope), so a documents-only key was refused on its own
     * transactions while a rows-only key could read them. Fix: accept both scopes, matching
     * the TablesDB variants.
     */
    public function testLegacyTransactionReadsAcceptDocumentsReadScope(): void
    {
        $fullKeyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Create a transaction with a write-capable key.
        $transaction = $this->client->call(Client::METHOD_POST, $this->getTransactionUrl(), $fullKeyHeaders);
        $this->assertEquals(201, $transaction['headers']['status-code']);
        $transactionId = $transaction['body']['$id'];

        // A key scoped to documents.read only (legacy Databases read scope).
        $readKey = $this->getNewKey(['documents.read']);
        $readHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $readKey,
        ];

        // Test for SUCCESS: GET and LIST of legacy transactions must accept documents.read.
        // Before the fix the routes required rows.read, so these returned 401.
        $get = $this->client->call(Client::METHOD_GET, $this->getTransactionUrl($transactionId), $readHeaders);
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals($transactionId, $get['body']['$id']);

        $list = $this->client->call(Client::METHOD_GET, $this->getTransactionUrl(), $readHeaders);
        $this->assertEquals(200, $list['headers']['status-code']);
    }

    private static array $setupCache = [];

    /**
     * Setup database, collection, and all attributes for parallel-safe tests.
     */
    protected function setupDatabaseAndCollection(): array
    {
        $cacheKey = $this->getProject()['$id'] ?? 'default';
        if (!empty(self::$setupCache[$cacheKey])) {
            return self::$setupCache[$cacheKey];
        }

        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        // Create database
        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'String Types Test Database'
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        // Create collection
        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', $headers, [
            'collectionId' => Id::unique(),
            'name' => 'String Types Collection',
            'documentSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $base = '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes';

        // Create varchar attributes
        $this->client->call(Client::METHOD_POST, $base . '/varchar', $headers, [
            'key' => 'varchar_field', 'size' => 255, 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/varchar', $headers, [
            'key' => 'varchar_with_default', 'size' => 100, 'required' => false, 'default' => 'hello world',
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/varchar', $headers, [
            'key' => 'varchar_required', 'size' => 50, 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/varchar', $headers, [
            'key' => 'varchar_array', 'size' => 64, 'required' => false, 'array' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/varchar', $headers, [
            'key' => 'varchar_min', 'size' => 1, 'required' => false,
        ]);

        // Wait for varchar attributes to be available before creating more
        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create text attributes
        $this->client->call(Client::METHOD_POST, $base . '/text', $headers, [
            'key' => 'text_field', 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/text', $headers, [
            'key' => 'text_with_default', 'required' => false, 'default' => 'This is a longer default text value that can contain more content.',
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/text', $headers, [
            'key' => 'text_required', 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/text', $headers, [
            'key' => 'text_array', 'required' => false, 'array' => true,
        ]);

        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create mediumtext attributes
        $this->client->call(Client::METHOD_POST, $base . '/mediumtext', $headers, [
            'key' => 'mediumtext_field', 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/mediumtext', $headers, [
            'key' => 'mediumtext_with_default', 'required' => false, 'default' => 'Default mediumtext content',
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/mediumtext', $headers, [
            'key' => 'mediumtext_required', 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/mediumtext', $headers, [
            'key' => 'mediumtext_array', 'required' => false, 'array' => true,
        ]);

        $this->waitForAllAttributes($databaseId, $collectionId);

        // Create longtext attributes
        $this->client->call(Client::METHOD_POST, $base . '/longtext', $headers, [
            'key' => 'longtext_field', 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/longtext', $headers, [
            'key' => 'longtext_with_default', 'required' => false, 'default' => 'Default longtext content for very large text storage',
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/longtext', $headers, [
            'key' => 'longtext_required', 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, $base . '/longtext', $headers, [
            'key' => 'longtext_array', 'required' => false, 'array' => true,
        ]);

        // Wait for all attributes to be available
        $this->waitForAllAttributes($databaseId, $collectionId);

        self::$setupCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'collectionId' => $collectionId,
        ];

        return self::$setupCache[$cacheKey];
    }

    public function testCreateStringTypesDatabase(): void
    {
        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'String Types Test Database'
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
    }

    public function testCreateStringTypesCollection(): void
    {
        $data = $this->setupDatabaseAndCollection();

        $collection = $this->client->call(Client::METHOD_GET, '/databases/' . $data['databaseId'] . '/collections/' . $data['collectionId'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $collection['headers']['status-code']);
        $this->assertEquals($data['collectionId'], $collection['body']['$id']);
    }

    public function testCreateVarcharAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Verify varchar attributes were created correctly
        $varchar = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $varchar['headers']['status-code']);
        $this->assertEquals('varchar_field', $varchar['body']['key']);
        $this->assertEquals('varchar', $varchar['body']['type']);
        $this->assertEquals(255, $varchar['body']['size']);
        $this->assertEquals(false, $varchar['body']['required']);
        $this->assertNull($varchar['body']['default']);
        $this->assertFalse($varchar['body']['encrypt']);

        // Verify varchar with default
        $varcharWithDefault = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $varcharWithDefault['headers']['status-code']);
        $this->assertEquals('hello world', $varcharWithDefault['body']['default']);

        // Verify required varchar
        $varcharRequired = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $varcharRequired['headers']['status-code']);
        $this->assertEquals(true, $varcharRequired['body']['required']);

        // Verify array varchar
        $varcharArray = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $varcharArray['headers']['status-code']);
        $this->assertEquals(true, $varcharArray['body']['array']);

        // Verify min size varchar
        $varcharMin = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_min', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $varcharMin['headers']['status-code']);
        $this->assertEquals(1, $varcharMin['body']['size']);

        // Test SUCCESS: Create encrypted varchar attribute
        $varcharEncrypted = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_encrypted',
            'size' => 256,
            'required' => false,
            'encrypt' => true,
        ]);

        $this->assertEquals(202, $varcharEncrypted['headers']['status-code']);
        $this->assertTrue($varcharEncrypted['body']['encrypt']);
    }

    public function testCreateVarcharAttributeFailures(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Test FAILURE: Size 0
        $varcharZero = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_zero',
            'size' => 0,
            'required' => false,
        ]);

        $this->assertEquals(400, $varcharZero['headers']['status-code']);

        // Test FAILURE: Negative size
        $varcharNegative = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_negative',
            'size' => -10,
            'required' => false,
        ]);

        $this->assertEquals(400, $varcharNegative['headers']['status-code']);

        // Test FAILURE: Size exceeds maximum (16382)
        $varcharTooLarge = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_too_large',
            'size' => 16382,
            'required' => false,
        ]);

        $this->assertEquals(400, $varcharTooLarge['headers']['status-code']);

        // Test FAILURE: Missing size parameter
        $varcharNoSize = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_no_size',
            'required' => false,
        ]);

        $this->assertEquals(400, $varcharNoSize['headers']['status-code']);

        // Test FAILURE: Default value exceeds size
        $varcharDefaultTooLong = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_default_too_long',
            'size' => 5,
            'required' => false,
            'default' => 'this is way too long for the size',
        ]);

        $this->assertEquals(400, $varcharDefaultTooLong['headers']['status-code']);

        // Test FAILURE: Duplicate key
        $varcharDuplicate = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_field', // Already exists
            'size' => 100,
            'required' => false,
        ]);

        $this->assertEquals(409, $varcharDuplicate['headers']['status-code']);

        // Test FAILURE: Encrypted varchar with size too small
        $varcharEncryptTooSmall = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_encrypt_small',
            'size' => 149,
            'required' => false,
            'encrypt' => true,
        ]);

        $this->assertEquals(400, $varcharEncryptTooSmall['headers']['status-code']);
    }

    public function testCreateTextAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $text = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/text_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $text['headers']['status-code']);
        $this->assertEquals('text_field', $text['body']['key']);
        $this->assertEquals('text', $text['body']['type']);
        $this->assertEquals(false, $text['body']['required']);
        $this->assertFalse($text['body']['encrypt']);

        // Verify text with default
        $textWithDefault = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/text_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $textWithDefault['headers']['status-code']);
        $this->assertEquals('This is a longer default text value that can contain more content.', $textWithDefault['body']['default']);

        // Verify required text
        $textRequired = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/text_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $textRequired['headers']['status-code']);
        $this->assertEquals(true, $textRequired['body']['required']);

        // Verify text array
        $textArray = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/text_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $textArray['headers']['status-code']);
        $this->assertEquals(true, $textArray['body']['array']);

        // Test SUCCESS: Create encrypted text attribute
        $textEncrypted = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/text', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'text_encrypted',
            'required' => false,
            'encrypt' => true,
        ]);

        $this->assertEquals(202, $textEncrypted['headers']['status-code']);
        $this->assertTrue($textEncrypted['body']['encrypt']);
    }

    public function testCreateMediumtextAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $mediumtext = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/mediumtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $mediumtext['headers']['status-code']);
        $this->assertEquals('mediumtext_field', $mediumtext['body']['key']);
        $this->assertEquals('mediumtext', $mediumtext['body']['type']);
        $this->assertEquals(false, $mediumtext['body']['required']);
        $this->assertFalse($mediumtext['body']['encrypt']);

        // Verify mediumtext with default
        $mediumtextWithDefault = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/mediumtext_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $mediumtextWithDefault['headers']['status-code']);

        // Verify required mediumtext
        $mediumtextRequired = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/mediumtext_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $mediumtextRequired['headers']['status-code']);
        $this->assertEquals(true, $mediumtextRequired['body']['required']);

        // Verify mediumtext array
        $mediumtextArray = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/mediumtext_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $mediumtextArray['headers']['status-code']);
        $this->assertEquals(true, $mediumtextArray['body']['array']);

        // Test SUCCESS: Create encrypted mediumtext attribute
        $mediumtextEncrypted = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/mediumtext', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'mediumtext_encrypted',
            'required' => false,
            'encrypt' => true,
        ]);

        $this->assertEquals(202, $mediumtextEncrypted['headers']['status-code']);
        $this->assertTrue($mediumtextEncrypted['body']['encrypt']);
    }

    public function testCreateLongtextAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $longtext = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/longtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $longtext['headers']['status-code']);
        $this->assertEquals('longtext_field', $longtext['body']['key']);
        $this->assertEquals('longtext', $longtext['body']['type']);
        $this->assertEquals(false, $longtext['body']['required']);
        $this->assertFalse($longtext['body']['encrypt']);

        // Verify longtext with default
        $longtextWithDefault = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/longtext_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $longtextWithDefault['headers']['status-code']);

        // Verify required longtext
        $longtextRequired = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/longtext_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $longtextRequired['headers']['status-code']);
        $this->assertEquals(true, $longtextRequired['body']['required']);

        // Verify longtext array
        $longtextArray = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/longtext_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $longtextArray['headers']['status-code']);
        $this->assertEquals(true, $longtextArray['body']['array']);

        // Test SUCCESS: Create encrypted longtext attribute
        $longtextEncrypted = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/longtext', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'longtext_encrypted',
            'required' => false,
            'encrypt' => true,
        ]);

        $this->assertEquals(202, $longtextEncrypted['headers']['status-code']);
        $this->assertTrue($longtextEncrypted['body']['encrypt']);
    }

    public function testListStringTypeAttributes(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Wait for attributes to be created
        $this->waitForAllAttributes($databaseId, $collectionId);

        $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $attributes = $response['body']['attributes'];
        $types = array_column($attributes, 'type');

        $this->assertContains('varchar', $types);
        $this->assertContains('text', $types);
        $this->assertContains('mediumtext', $types);
        $this->assertContains('longtext', $types);
    }

    public function testGetCollectionWithStringTypeAttributes(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $encryptedVarchar = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'varchar_encrypted_collection',
            'size' => 256,
            'required' => false,
            'encrypt' => true,
        ]);

        $this->assertEquals(202, $encryptedVarchar['headers']['status-code']);

        $this->waitForAllAttributes($databaseId, $collectionId);

        $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $attributes = $response['body']['attributes'];
        $types = array_column($attributes, 'type');

        $this->assertContains('varchar', $types);
        $this->assertContains('text', $types);
        $this->assertContains('mediumtext', $types);
        $this->assertContains('longtext', $types);

        // Ensure encrypt flag is present and boolean for all string-like types
        $attributesByKey = [];
        foreach ($attributes as $attribute) {
            $attributesByKey[$attribute['key']] = $attribute;
        }

        $this->assertArrayHasKey('varchar_field', $attributesByKey);
        $this->assertFalse($attributesByKey['varchar_field']['encrypt']);

        $this->assertArrayHasKey('text_field', $attributesByKey);
        $this->assertFalse($attributesByKey['text_field']['encrypt']);

        $this->assertArrayHasKey('mediumtext_field', $attributesByKey);
        $this->assertFalse($attributesByKey['mediumtext_field']['encrypt']);

        $this->assertArrayHasKey('longtext_field', $attributesByKey);
        $this->assertFalse($attributesByKey['longtext_field']['encrypt']);

        $this->assertArrayHasKey('varchar_encrypted_collection', $attributesByKey);
        $this->assertTrue($attributesByKey['varchar_encrypted_collection']['encrypt']);
    }

    public function testUpdateVarcharAttribute(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports VARCHAR type');
    }

    public function testUpdateTextAttribute(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports TEXT type');
    }

    public function testUpdateMediumtextAttribute(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports MEDIUMTEXT type');
    }

    public function testUpdateLongtextAttribute(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports LONGTEXT type');
    }

    public function testCreateDocumentWithStringTypes(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Test SUCCESS: Create document with all string types
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documentId' => Id::unique(),
            'data' => [
                'varchar_field' => 'Test varchar value',
                'varchar_required' => 'Required value',
                'text_field' => 'This is a text field with more content.',
                'text_required' => 'Required text',
                'mediumtext_field' => 'Medium text content here',
                'mediumtext_required' => 'Required mediumtext',
                'longtext_field' => 'Long text content for storing large amounts of data',
                'longtext_required' => 'Required longtext',
                'varchar_array' => ['item1', 'item2', 'item3'],
                'text_array' => ['text item 1', 'text item 2'],
                'mediumtext_array' => ['mediumtext item 1'],
                'longtext_array' => ['longtext item 1', 'longtext item 2'],
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $document['headers']['status-code']);
        $this->assertEquals('Test varchar value', $document['body']['varchar_field']);
        $this->assertEquals('Required value', $document['body']['varchar_required']);
        $this->assertEquals('This is a text field with more content.', $document['body']['text_field']);
        $this->assertEquals('Required text', $document['body']['text_required']);
        $this->assertEquals('Medium text content here', $document['body']['mediumtext_field']);
        $this->assertEquals('Long text content for storing large amounts of data', $document['body']['longtext_field']);
        $this->assertCount(3, $document['body']['varchar_array']);
        $this->assertCount(2, $document['body']['text_array']);
    }

    public function testCreateDocumentWithDefaultValues(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Test SUCCESS: Create document using default values
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documentId' => Id::unique(),
            'data' => [
                'varchar_field' => 'Value',
                'varchar_required' => 'Required',
                'text_required' => 'Required text',
                'mediumtext_required' => 'Required mediumtext',
                'longtext_required' => 'Required longtext',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $document['headers']['status-code']);
        // Check that default values are applied (original defaults, update tests are skipped)
        $this->assertEquals('hello world', $document['body']['varchar_with_default']);
        $this->assertEquals('This is a longer default text value that can contain more content.', $document['body']['text_with_default']);
    }

    public function testCreateDocumentFailures(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Test FAILURE: Missing required field
        $docMissingRequired = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'documentId' => Id::unique(),
            'data' => [
                'varchar_field' => 'Value',
                // Missing varchar_required, text_required, etc.
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(400, $docMissingRequired['headers']['status-code']);
    }

    public function testGetVarcharAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals('varchar_with_default', $attribute['body']['key']);
        $this->assertEquals('varchar', $attribute['body']['type']);
        $this->assertEquals(100, $attribute['body']['size']);
    }

    public function testGetTextAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/text_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals('text_field', $attribute['body']['key']);
        $this->assertEquals('text', $attribute['body']['type']);
    }

    public function testGetMediumtextAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/mediumtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals('mediumtext_field', $attribute['body']['key']);
        $this->assertEquals('mediumtext', $attribute['body']['type']);
    }

    public function testGetLongtextAttribute(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/longtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $attribute['headers']['status-code']);
        $this->assertEquals('longtext_field', $attribute['body']['key']);
        $this->assertEquals('longtext', $attribute['body']['type']);
    }

    public function testDeleteStringTypeAttributes(): void
    {
        $data = $this->setupDatabaseAndCollection();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];

        // Test SUCCESS: Delete varchar attribute
        $deleteVarchar = $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_min', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(204, $deleteVarchar['headers']['status-code']);

        // Wait for async deletion to complete
        // Poll until async deletion completes
        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/varchar_min', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(404, $response['headers']['status-code']);
        }, 30000, 250);
    }

    /** The fields the Redis adapter keeps in a hash (its version, and a purge's grace window), not the list cache's. */
    private const array REDIS_FIELDS = ['__utopia_version__', '__utopia_tomb__'];

    private \Redis $redis;

    private function setUpListCacheRust(): void
    {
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

    #[Group('rustReads')]
    public function testEachRuntimeServesWhatTheOtherCached(): void
    {
        $this->setUpListCacheRust();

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

        // The proxy may serve both list APIs through Rust. Keep the two cache readers independent.
        $php = (new Client())->setEndpoint('http://appwrite/v1');
        foreach ([$secured, $open] as $collectionId) {
            foreach ($callers as $caller => $headers) {
                foreach ($lists as $list => $queries) {
                    foreach ([[$php, $this->rust], [$this->rust, $php]] as [$writer, $reader]) {
                        $this->crossRead($databaseId, $collectionId, $headers, $queries, $writer, $reader, "{$collectionId} {$caller} {$list}");
                    }
                }
            }
        }

        // `total=false` reads the documents cached with a total: the same field.
        $this->crossRead($databaseId, $secured, $key, [], $php, $this->rust, 'no total', '&total=false');
        // Related rows are cached the same way, nested in the ones listed.
        $keepers = $this->create($key, $this->getContainerUrl($databaseId), [
            'collectionId' => Id::unique(),
            'name' => 'Keepers',
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->create($key, $this->getSchemaUrl($databaseId, $keepers, 'string'), ['key' => 'pin', 'size' => 256, 'required' => false, 'encrypt' => true]);
        $this->waitForAttribute($databaseId, $keepers, 'pin');
        $this->create($key, $this->getSchemaUrl($databaseId, $secured, 'relationship'), ['relatedCollectionId' => $keepers, 'type' => 'manyToOne', 'key' => 'keeper']);
        $this->waitForAttribute($databaseId, $secured, 'keeper');
        $this->create($key, $this->getRecordUrl($databaseId, $keepers), ['documentId' => 'k1', 'data' => ['pin' => 'related plaintext']]);
        $update = $this->client->call(Client::METHOD_PATCH, $this->getRecordUrl($databaseId, $secured, 'd1'), $key, ['data' => ['keeper' => 'k1']]);
        $this->assertSame(200, $update['headers']['status-code'], \json_encode($update['body']));
        $nested = [Query::equal('$id', ['d1'])->toString(), Query::select(['*', 'keeper.*'])->toString()];
        foreach ([[$php, $this->rust], [$this->rust, $php]] as [$writer, $reader]) {
            $this->crossRead($databaseId, $secured, $key, $nested, $writer, $reader, 'nested rows');
            $this->crossRead($databaseId, $secured, $key, $nested, $writer, $reader, 'nested rows, each reads the schema', schema: false);
            $row = $this->read($reader, $this->target($databaseId, $secured, $nested, ''), $key)['body']['documents'][0];
            $this->assertSame('own plaintext', $row['secret']);
            $this->assertSame('related plaintext', $row['keeper']['pin']);
        }

        // TablesDB lists rows through the same cache.
        $this->crossRead($databaseId, $secured, $key, [], $this->rust, $php, 'rows', '', true);

        $paths = [
            'documents' => $this->getRecordUrl($databaseId, $secured),
            'rows' => "/tablesdb/$databaseId/tables/$secured/rows",
        ];
        foreach ($paths as $field => $path) {
            foreach ([[$php, $this->rust], [$this->rust, $php]] as [$writer, $reader]) {
                $this->redis->del($this->keyOf($secured) ?? 'none');
                $this->crossReadQuery($writer, $reader, $key, $path, $field, $secured);
            }
        }

        // A permission write purges the collection: its version changes, so what was cached
        // before is read by neither runtime.
        $this->redis->del($this->keyOf($secured) ?? 'none');
        $target = $this->target($databaseId, $secured, [], '');
        $this->assertSame('miss', $this->read($php, $target, $key)['headers']['x-appwrite-cache'] ?? null);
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
        $this->assertSame('hit', $this->read($php, $target, $key)['headers']['x-appwrite-cache'] ?? null);
    }

    #[Group('rustReads')]
    public function testEachRuntimeReadsTheDocumentsTheOtherCached(): void
    {
        $this->setUpListCacheRust();

        $project = $this->getProject();
        $key = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        // An encrypted value of the document itself.
        $databaseId = $this->create($key, $this->getApiBasePath(), ['databaseId' => Id::unique(), 'name' => 'Documents']);
        $collectionId = $this->create($key, $this->getContainerUrl($databaseId), [
            'collectionId' => Id::unique(),
            'name' => 'Vaults',
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->create($key, $this->getSchemaUrl($databaseId, $collectionId, 'string'), ['key' => 'secret', 'size' => 256, 'required' => false, 'encrypt' => true]);
        $this->waitForAttribute($databaseId, $collectionId, 'secret');
        $documentId = $this->create($key, $this->getRecordUrl($databaseId, $collectionId), ['documentId' => Id::unique(), 'data' => ['secret' => 'own plaintext']]);

        // One of a row nested in it: a function's variable.
        $functionId = $this->create($key, '/functions', ['functionId' => Id::unique(), 'name' => 'Cached', 'runtime' => 'node-22', 'entrypoint' => 'index.js']);
        $this->create($key, "/functions/{$functionId}/variables", ['variableId' => Id::unique(), 'key' => 'TOKEN', 'value' => 'nested plaintext', 'secret' => false]);

        $php = (new Client())->setEndpoint('http://appwrite/v1');
        foreach ([[$php, $this->rust], [$this->rust, $php]] as [$writer, $reader]) {
            $case = $writer === $php ? 'PHP writes' : 'Rust writes';
            $document = $this->crossReadDocument($this->getRecordUrl($databaseId, $collectionId, $documentId), $documentId, $key, $writer, $reader, $case);
            $this->assertSame('own plaintext', $document['secret'], $case);
            $function = $this->crossReadDocument("/functions/{$functionId}", $functionId, $key, $writer, $reader, $case);
            $this->assertSame('nested plaintext', $function['vars'][0]['value'] ?? null, $case);
        }
    }

    /**
     * `$writer` reads the document into an empty cache key, with its encrypted values as they are stored, and
     * `$reader` serves it from there: it stores nothing of its own.
     */
    private function crossReadDocument(string $path, string $documentId, array $headers, Client $writer, Client $reader, string $case): array
    {
        $case .= " {$path}";
        $keys = fn (): array => \array_values($this->redis->keys('*:collection:*:' . $documentId) ?: []);
        foreach ($keys() as $stale) {
            $this->redis->del($stale);
        }

        $written = $this->read($writer, $path, $headers);
        $this->assertSame(200, $written['headers']['status-code'], $case . ': ' . \json_encode($written['body']));
        $cached = $keys();
        $this->assertCount(1, $cached, $case);
        $fields = $this->stored($cached[0]);
        $this->assertNotEmpty($fields, $case);
        foreach ($fields as $value) {
            $this->assertStringNotContainsString(\bin2hex('plaintext'), $value, $case);
            $this->assertStringContainsString(\bin2hex('"iv":'), $value, $case);
        }

        $served = $this->read($reader, $path, $headers);
        $this->assertSame(200, $served['headers']['status-code'], $case . ': ' . \json_encode($served['body']));
        $this->assertSame($written['body'], $served['body'], $case);
        $this->assertSame($fields, $this->stored($cached[0]), $case);

        return $served['body'];
    }

    /**
     * `$writer` reads the list into an empty hash, `$reader` serves it from there, the same; then
     * the other way around.
     */
    private function crossRead(string $databaseId, string $collectionId, array $headers, array $queries, Client $writer, Client $reader, string $case, string $extra = '', bool $rows = false, bool $schema = true): void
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
        // `<prefix>:documents:2:<schema>`, `<prefix>:operations:2:<schema>` and `<prefix>:total`
        $types = \array_map(fn (string $field): string => match (true) {
            \str_ends_with($field, ':total') => 'total',
            default => \implode(':', \array_slice(\explode(':', $field), -3, 2)),
        }, \array_keys($fields));
        $this->assertSame(match (true) {
            $empty => ['total'],
            \str_contains($extra, 'total=false') => ['documents:2', 'operations:2'],
            default => ['documents:2', 'operations:2', 'total'],
        }, $types, $case);
        // Encrypted values are cached as they are stored.
        foreach ($fields as $value) {
            $this->assertStringNotContainsString(\bin2hex('plaintext'), $value, $case);
        }

        // Without $schema, the reader reads the collection from the database too, not from the writer's cache.
        foreach ($schema ? [] : ($this->redis->keys('*:collection:*:' . $collectionId) ?: []) as $cached) {
            $this->redis->del($cached);
        }
        $served = $this->read($reader, $target, $headers);
        $this->assertSame(200, $served['headers']['status-code'], $case . ': ' . \json_encode($served['body']));
        // A miss leaves the reader's own fields beside the writer's: the difference tells what they disagree on.
        $found = \json_encode(['writer' => \array_keys($fields), 'both' => \array_keys($this->fields($collectionId)), 'version' => $this->version($collectionId)]);
        $this->assertSame($empty ? 'miss' : 'hit', $served['headers']['x-appwrite-cache'] ?? null, "{$case} {$found}");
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

    private function crossReadQuery(Client $writer, Client $reader, array $headers, string $path, string $field, string $collectionId): void
    {
        $params = ['queries' => [Query::limit(1)->toString()], 'ttl' => 86400];
        $posted = $this->read($writer, "$path/query", $headers, $params);
        $this->assertSame(200, $posted['headers']['status-code'], $path);
        $this->assertSame('miss', $posted['headers']['x-appwrite-cache'] ?? null, $path);
        $this->assertNotEmpty($posted['body'][$field]);
        $served = $this->read($reader, $path . '?' . \http_build_query($params), $headers);
        $this->assertSame(200, $served['headers']['status-code'], $path);
        $this->assertSame('hit', $served['headers']['x-appwrite-cache'] ?? null, $path);
        $this->assertSame($posted['body'], $served['body'], $path);

        $params['queries'] = [Query::limit(2)->toString()];
        $counted = $this->read($writer, $path . '?' . \http_build_query($params), $headers);
        $this->assertSame(200, $counted['headers']['status-code'], $path);
        $this->assertSame('miss', $counted['headers']['x-appwrite-cache'] ?? null, $path);
        $this->assertGreaterThan(0, $counted['body']['total']);
        $fields = $this->fields($collectionId);
        $uncounted = $this->read($reader, "$path/query", $headers, $params + ['total' => false]);
        $this->assertSame(200, $uncounted['headers']['status-code'], $path);
        $this->assertSame('hit', $uncounted['headers']['x-appwrite-cache'] ?? null, $path);
        $this->assertSame(0, $uncounted['body']['total']);
        $this->assertSame($counted['body'][$field], $uncounted['body'][$field], $path);

        // A reader that skips the count must leave the cached total intact.
        $again = $this->read($reader, $path . '?' . \http_build_query($params), $headers);
        $this->assertSame(200, $again['headers']['status-code'], $path);
        $this->assertSame('hit', $again['headers']['x-appwrite-cache'] ?? null, $path);
        $this->assertSame($counted['body'], $again['body'], $path);
        $this->assertSame($fields, $this->fields($collectionId), $path);
    }

    private function target(string $databaseId, string $collectionId, array $queries, string $extra, bool $rows = false): string
    {
        $path = $rows
            ? "/tablesdb/{$databaseId}/tables/{$collectionId}/rows"
            : $this->getRecordUrl($databaseId, $collectionId);
        $query = \implode('&', \array_map(fn (string $q): string => 'queries[]=' . \rawurlencode($q), $queries));

        return $path . '?ttl=600' . ($query === '' ? '' : '&' . $query) . $extra;
    }

    private function read(Client $client, string $target, array $headers, ?array $body = null): array
    {
        $headers['host'] = \parse_url($this->endpoint, PHP_URL_HOST);
        if ($client === $this->rust) {
            $headers['x-appwrite-fallback'] = '1';
        }

        return $client->call($body === null ? Client::METHOD_GET : Client::METHOD_POST, $target, $headers, $body ?? [], followRedirects: false);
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

        return $key === null ? [] : $this->stored($key);
    }

    /**
     * {@see self::fields()} of any cache key.
     *
     * @return array<string, string>
     */
    private function stored(string $key): array
    {
        $fields = $this->redis->hGetAll($key) ?: [];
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
            ['string', ['key' => 'secret', 'size' => 256, 'required' => false, 'encrypt' => true]],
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
            ['d1', ['title' => 'Dune/1', 'path' => 'a/b', 'nom' => ['naïve', '日本', '😀'], 'secret' => 'own plaintext', 'count' => 9007199254740993, 'ratio' => 0.1, 'done' => true, 'when' => '2024-02-01T00:00:00.000+00:00', 'kind' => 'a/b'], [Permission::read(Role::any())]],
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

    public function testUniqueIndexOverDuplicateRowsEndsFailedWithTheReason(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, $this->getApiBasePath(), $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Schema Rejection DB',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, $this->getContainerUrl($databaseId), $headers, [
            $this->getContainerIdParam() => Id::unique(),
            'name' => 'Operators',
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $attribute = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId, 'string'), $headers, [
            'key' => 'email',
            'size' => 128,
            'required' => false,
        ]);
        $this->assertSame(202, $attribute['headers']['status-code']);
        $this->waitForAttribute($databaseId, $collectionId, 'email');

        foreach ([Id::unique(), Id::unique()] as $documentId) {
            $document = $this->client->call(Client::METHOD_POST, $this->getRecordUrl($databaseId, $collectionId), $headers, [
                $this->getRecordIdParam() => $documentId,
                'data' => ['email' => 'same@example.com'],
            ]);
            $this->assertSame(201, $document['headers']['status-code']);
        }

        $index = $this->client->call(Client::METHOD_POST, $this->getIndexUrl($databaseId, $collectionId), $headers, [
            'key' => 'email_unique',
            'type' => 'unique',
            $this->getIndexAttributesParam() => ['email'],
        ]);
        $this->assertSame(202, $index['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $collectionId, $headers) {
            $index = $this->client->call(Client::METHOD_GET, $this->getIndexUrl($databaseId, $collectionId, 'email_unique'), $headers);

            $this->assertSame(200, $index['headers']['status-code']);
            $this->assertSame('failed', $index['body']['status']);
            $this->assertNotEmpty($index['body']['error'], 'The customer learns why from the index itself, so the reason has to be on it');
        }, 120000, 500);

        // The worker moved on: the next schema job on the same collection is built.
        $next = $this->client->call(Client::METHOD_POST, $this->getSchemaUrl($databaseId, $collectionId, 'string'), $headers, [
            'key' => 'name',
            'size' => 64,
            'required' => false,
        ]);
        $this->assertSame(202, $next['headers']['status-code']);
        $this->waitForAttribute($databaseId, $collectionId, 'name');
    }
}
