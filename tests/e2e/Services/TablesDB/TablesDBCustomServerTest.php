<?php

declare(strict_types=1);

namespace Tests\E2E\Services\TablesDB;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ApiTablesDB;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\SchemaPolling;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\Databases\DatabasesBase;
use Tests\E2E\Traits\DatabasesUrlHelpers;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;

final class TablesDBCustomServerTest extends Scope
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
    use ApiTablesDB;
    use DatabasesUrlHelpers;
    use SchemaPolling;

    public function testListTablesByRowSecurity(): void
    {
        $path = $this->getContainerUrl($this->setupDatabase()['databaseId']);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $ids = [Id::unique(), Id::unique()];
        foreach ($ids as $i => $id) {
            $created = $this->client->call(Client::METHOD_POST, $path, $headers, [
                'tableId' => $id,
                'name' => $id,
                'rowSecurity' => $i === 1,
            ]);
            $this->assertSame(201, $created['headers']['status-code']);
        }

        // Restrict the query to this pair because the test database is shared.
        $pair = Query::equal('$id', $ids)->toString();
        foreach ([
            [Query::equal('rowSecurity', [true]), [$ids[1]]],
            [Query::or([Query::equal('rowSecurity', [false]), Query::equal('name', ['missing'])]), [$ids[0]]],
            [Query::orderDesc('rowSecurity'), [$ids[1], $ids[0]]],
        ] as [$query, $expected]) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [$pair, $query->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(\count($expected), $response['body']['total']);
            $this->assertSame($expected, \array_column($response['body']['tables'], '$id'));
        }
    }

    private static array $stringSetupCache = [];

    /**
     * Setup database, table, and all columns for parallel-safe tests.
     */
    protected function setupStringDatabaseAndTable(): array
    {
        $cacheKey = $this->getProject()['$id'] ?? 'default';
        if (!empty(self::$stringSetupCache[$cacheKey])) {
            return self::$stringSetupCache[$cacheKey];
        }

        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        // Create database
        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'String Types Test Database'
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        // Create table
        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'String Types Table',
            'rowSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $table['headers']['status-code']);
        $tableId = $table['body']['$id'];

        // Create varchar columns
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', $headers, [
            'key' => 'varchar_field', 'size' => 255, 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', $headers, [
            'key' => 'varchar_with_default', 'size' => 100, 'required' => false, 'default' => 'hello world',
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', $headers, [
            'key' => 'varchar_required', 'size' => 50, 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', $headers, [
            'key' => 'varchar_array', 'size' => 64, 'required' => false, 'array' => true,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', $headers, [
            'key' => 'varchar_min', 'size' => 1, 'required' => false,
        ]);

        $this->waitForAllAttributes($databaseId, $tableId);

        // Create text columns
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text', $headers, [
            'key' => 'text_field', 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text', $headers, [
            'key' => 'text_with_default', 'required' => false, 'default' => 'This is a longer default text value that can contain more content.',
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text', $headers, [
            'key' => 'text_required', 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text', $headers, [
            'key' => 'text_array', 'required' => false, 'array' => true,
        ]);

        $this->waitForAllAttributes($databaseId, $tableId);

        // Create mediumtext columns
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext', $headers, [
            'key' => 'mediumtext_field', 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext', $headers, [
            'key' => 'mediumtext_with_default', 'required' => false, 'default' => 'Default mediumtext content',
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext', $headers, [
            'key' => 'mediumtext_required', 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext', $headers, [
            'key' => 'mediumtext_array', 'required' => false, 'array' => true,
        ]);

        $this->waitForAllAttributes($databaseId, $tableId);

        // Create longtext columns
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext', $headers, [
            'key' => 'longtext_field', 'required' => false,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext', $headers, [
            'key' => 'longtext_with_default', 'required' => false, 'default' => 'Default longtext content for very large text storage',
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext', $headers, [
            'key' => 'longtext_required', 'required' => true,
        ]);
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext', $headers, [
            'key' => 'longtext_array', 'required' => false, 'array' => true,
        ]);

        // Create one encrypted column per type
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', $headers, [
            'key' => 'varchar_secret', 'size' => 255, 'required' => false, 'encrypt' => true,
        ]);
        foreach (['text', 'mediumtext', 'longtext'] as $type) {
            $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/' . $type, $headers, [
                'key' => $type . '_secret', 'required' => false, 'encrypt' => true,
            ]);
        }

        // Cache before waiting so that if waitForAllAttributes times out,
        // subsequent calls don't try to re-create the same columns (causing 409)
        self::$stringSetupCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'tableId' => $tableId,
        ];

        // Wait for all columns to be available
        $this->waitForAllAttributes($databaseId, $tableId);

        return self::$stringSetupCache[$cacheKey];
    }

    public function testCreateStringTypesDatabase(): void
    {
        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'databaseId' => Id::unique(),
            'name' => 'String Types Test Database'
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
    }

    public function testCreateStringTypesTable(): void
    {
        $data = $this->setupStringDatabaseAndTable();

        $table = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $data['databaseId'] . '/tables/' . $data['tableId'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $table['headers']['status-code']);
        $this->assertEquals($data['tableId'], $table['body']['$id']);
    }

    public function testCreateVarcharColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Verify varchar columns were created correctly
        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('varchar_field', $column['body']['key']);
        $this->assertEquals('varchar', $column['body']['type']);
        $this->assertEquals(255, $column['body']['size']);
        $this->assertEquals(false, $column['body']['required']);
        $this->assertNull($column['body']['default']);
        $this->assertFalse($column['body']['encrypt']);

        // Verify varchar with default
        $columnDefault = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnDefault['headers']['status-code']);
        $this->assertEquals('hello world', $columnDefault['body']['default']);

        // Verify required varchar
        $columnRequired = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnRequired['headers']['status-code']);
        $this->assertEquals(true, $columnRequired['body']['required']);

        // Verify array varchar
        $columnArray = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnArray['headers']['status-code']);
        $this->assertEquals(true, $columnArray['body']['array']);

        // Verify min size varchar
        $columnMin = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_min', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnMin['headers']['status-code']);
        $this->assertEquals(1, $columnMin['body']['size']);

        // Test SUCCESS: Create encrypted varchar column
        $varcharEncrypted = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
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

    public function testCreateVarcharColumnFailures(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Test FAILURE: Size 0
        $varcharZero = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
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
        $varcharNegative = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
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
        $varcharTooLarge = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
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
        $varcharNoSize = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'varchar_no_size',
            'required' => false,
        ]);

        $this->assertEquals(400, $varcharNoSize['headers']['status-code']);

        // Test FAILURE: Default value exceeds size
        $varcharDefaultTooLong = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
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
        $varcharDuplicate = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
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
        $varcharEncryptTooSmall = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar', [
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

    public function testCreateTextColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('text_field', $column['body']['key']);
        $this->assertEquals('text', $column['body']['type']);
        $this->assertEquals(false, $column['body']['required']);

        // Verify text with default
        $columnDefault = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnDefault['headers']['status-code']);
        $this->assertEquals('This is a longer default text value that can contain more content.', $columnDefault['body']['default']);

        // Verify required text
        $columnRequired = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnRequired['headers']['status-code']);
        $this->assertEquals(true, $columnRequired['body']['required']);

        // Verify text array
        $columnArray = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnArray['headers']['status-code']);
        $this->assertEquals(true, $columnArray['body']['array']);
        // Test SUCCESS: Create encrypted text column
        $textEncrypted = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text', [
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

    public function testCreateMediumtextColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('mediumtext_field', $column['body']['key']);
        $this->assertEquals('mediumtext', $column['body']['type']);
        $this->assertEquals(false, $column['body']['required']);

        // Verify mediumtext with default
        $columnDefault = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnDefault['headers']['status-code']);

        // Verify required mediumtext
        $columnRequired = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnRequired['headers']['status-code']);
        $this->assertEquals(true, $columnRequired['body']['required']);

        // Verify mediumtext array
        $columnArray = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnArray['headers']['status-code']);
        $this->assertEquals(true, $columnArray['body']['array']);

        // Test SUCCESS: Create encrypted mediumtext column
        $mediumtextEncrypted = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext', [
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

    public function testCreateLongtextColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('longtext_field', $column['body']['key']);
        $this->assertEquals('longtext', $column['body']['type']);
        $this->assertEquals(false, $column['body']['required']);

        // Verify longtext with default
        $columnDefault = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnDefault['headers']['status-code']);

        // Verify required longtext
        $columnRequired = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext_required', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnRequired['headers']['status-code']);
        $this->assertEquals(true, $columnRequired['body']['required']);

        // Verify longtext array
        $columnArray = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext_array', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $columnArray['headers']['status-code']);
        $this->assertEquals(true, $columnArray['body']['array']);

        // Test SUCCESS: Create encrypted longtext column
        $longtextEncrypted = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext', [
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

    public function testUpdateVarcharColumn(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports VARCHAR type');
    }

    public function testUpdateTextColumn(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports TEXT type');
    }

    public function testUpdateMediumtextColumn(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports MEDIUMTEXT type');
    }

    public function testUpdateLongtextColumn(): void
    {
        $this->markTestSkipped('Skipped until utopia-php/database updateAttribute supports LONGTEXT type');
    }

    public function testCreateRowWithStringTypes(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Test SUCCESS: Create row with all string types
        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'rowId' => Id::unique(),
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

        $this->assertEquals(201, $row['headers']['status-code']);
        $this->assertEquals('Test varchar value', $row['body']['varchar_field']);
        $this->assertEquals('Required value', $row['body']['varchar_required']);
        $this->assertEquals('This is a text field with more content.', $row['body']['text_field']);
        $this->assertEquals('Required text', $row['body']['text_required']);
        $this->assertEquals('Medium text content here', $row['body']['mediumtext_field']);
        $this->assertEquals('Long text content for storing large amounts of data', $row['body']['longtext_field']);
        $this->assertCount(3, $row['body']['varchar_array']);
        $this->assertCount(2, $row['body']['text_array']);
    }

    public function testCreateRowWithDefaultValues(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Test SUCCESS: Create row using default values
        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'rowId' => Id::unique(),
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

        $this->assertEquals(201, $row['headers']['status-code']);
        // Check that default values are applied (original defaults, update tests are skipped)
        $this->assertEquals('hello world', $row['body']['varchar_with_default']);
        $this->assertEquals('This is a longer default text value that can contain more content.', $row['body']['text_with_default']);
    }

    public function testCreateRowFailures(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Test FAILURE: Missing required field
        $rowMissingRequired = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'rowId' => Id::unique(),
            'data' => [
                'varchar_field' => 'Value',
                // Missing varchar_required, text_required, etc.
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(400, $rowMissingRequired['headers']['status-code']);
    }

    public function testGetVarcharColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_with_default', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('varchar_with_default', $column['body']['key']);
        $this->assertEquals('varchar', $column['body']['type']);
        $this->assertEquals(100, $column['body']['size']);
    }

    public function testGetTextColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/text_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('text_field', $column['body']['key']);
        $this->assertEquals('text', $column['body']['type']);
    }

    public function testGetMediumtextColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/mediumtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('mediumtext_field', $column['body']['key']);
        $this->assertEquals('mediumtext', $column['body']['type']);
    }

    public function testGetLongtextColumn(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/longtext_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $column['headers']['status-code']);
        $this->assertEquals('longtext_field', $column['body']['key']);
        $this->assertEquals('longtext', $column['body']['type']);
    }

    public function testGetTableWithStringTypeColumns(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Test SUCCESS: Get full table - verifies Table model serializes all string column types
        $table = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(200, $table['headers']['status-code']);
        $this->assertEquals($tableId, $table['body']['$id']);
        $this->assertIsArray($table['body']['columns']);

        // Extract column types from the response
        $columnTypes = array_map(fn ($col) => $col['type'], $table['body']['columns']);

        // Verify all new string types are present and properly serialized
        $this->assertContains('varchar', $columnTypes, 'Table response should contain varchar columns');
        $this->assertContains('text', $columnTypes, 'Table response should contain text columns');
        $this->assertContains('mediumtext', $columnTypes, 'Table response should contain mediumtext columns');
        $this->assertContains('longtext', $columnTypes, 'Table response should contain longtext columns');

        // Verify column keys are present
        $columnKeys = array_map(fn ($col) => $col['key'], $table['body']['columns']);
        $this->assertContains('varchar_field', $columnKeys);
        $this->assertContains('text_field', $columnKeys);
        $this->assertContains('mediumtext_field', $columnKeys);
        $this->assertContains('longtext_field', $columnKeys);
    }

    public function testListColumnsWithStringTypes(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Test SUCCESS: List all columns - verifies ColumnList model serializes all string column types
        $columns = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'queries' => [Query::limit(100)->toString()],
        ]);

        $this->assertEquals(200, $columns['headers']['status-code']);
        $this->assertIsArray($columns['body']['columns']);
        $this->assertGreaterThan(0, $columns['body']['total']);

        // Extract column types from the response
        $columnTypes = array_map(fn ($col) => $col['type'], $columns['body']['columns']);

        // Verify all new string types are present and properly serialized
        $this->assertContains('varchar', $columnTypes, 'Column list should contain varchar columns');
        $this->assertContains('text', $columnTypes, 'Column list should contain text columns');
        $this->assertContains('mediumtext', $columnTypes, 'Column list should contain mediumtext columns');
        $this->assertContains('longtext', $columnTypes, 'Column list should contain longtext columns');

        $encrypt = array_column($columns['body']['columns'], 'encrypt', 'key');
        foreach (['varchar', 'text', 'mediumtext', 'longtext'] as $type) {
            $this->assertTrue($encrypt[$type . '_secret'], "Column list should report {$type}_secret as encrypted");
            $this->assertFalse($encrypt[$type . '_field'], "Column list should report {$type}_field as not encrypted");
        }
    }

    public function testDeleteStringTypeColumns(): void
    {
        $data = $this->setupStringDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Test SUCCESS: Delete varchar column
        $deleteVarchar = $this->client->call(Client::METHOD_DELETE, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_min', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]);

        $this->assertEquals(204, $deleteVarchar['headers']['status-code']);

        // Poll until async deletion completes. Timeout raised to 60s to match
        // the migration-polling and schema-polling defaults used elsewhere —
        // shared-mode CI delete-worker contention can exceed the original 30s.
        $this->assertEventually(function () use ($databaseId, $tableId) {
            $response = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/varchar_min', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(404, $response['headers']['status-code']);
        }, 60000, 250);
    }

    private static array $numericSetupCache = [];

    /**
     * Setup database, table, and numeric columns for parallel-safe tests.
     */
    protected function setupNumericDatabaseAndTable(): array
    {
        $cacheKey = $this->getProject()['$id'] ?? 'default';
        if (!empty(self::$numericSetupCache[$cacheKey])) {
            return self::$numericSetupCache[$cacheKey];
        }

        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Numeric Types Test Database',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'Numeric Types Table',
            'rowSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $table['headers']['status-code']);
        $tableId = $table['body']['$id'];

        // Create integer column
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer', $headers, [
            'key' => 'integer_field',
            'required' => false,
            'min' => -10,
            'max' => 10,
            'default' => 0,
        ]);

        // Create bigint column
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint', $headers, [
            'key' => 'bigint_field',
            'required' => false,
            'min' => -9007199254740991,
            'max' => 9007199254740991,
            'default' => 9007199254740000,
        ]);

        // Create unsigned integer column
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer', $headers, [
            'key' => 'unsigned_int_field',
            'required' => false,
            'min' => 0,
            'max' => 100,
            'default' => 0,
            'signed' => false,
        ]);

        // Create unsigned bigint column
        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint', $headers, [
            'key' => 'unsigned_bigint_field',
            'required' => false,
            'min' => 0,
            'max' => 9223372036854775807,
            'default' => 0,
            'signed' => false,
        ]);

        // Cache before waiting so that if waitForAllAttributes times out,
        // subsequent calls don't try to re-create the same columns (causing 409)
        self::$numericSetupCache[$cacheKey] = [
            'databaseId' => $databaseId,
            'tableId' => $tableId,
        ];

        // Wait for all columns to be available
        $this->waitForAllAttributes($databaseId, $tableId);

        return self::$numericSetupCache[$cacheKey];
    }

    /**
     * Setup database/table without caching so mutations (update/delete) don't
     * affect other tests that might be executed in a different order.
     */
    protected function setupFreshDatabaseAndTable(): array
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Numeric Types Test Database',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'Numeric Types Table',
            'rowSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $table['headers']['status-code']);
        $tableId = $table['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer', $headers, [
            'key' => 'integer_field',
            'required' => false,
            'min' => -10,
            'max' => 10,
            'default' => 0,
        ]);

        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint', $headers, [
            'key' => 'bigint_field',
            'required' => false,
            'min' => -9007199254740991,
            'max' => 9007199254740991,
            'default' => 9007199254740000,
        ]);

        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer', $headers, [
            'key' => 'unsigned_int_field',
            'required' => false,
            'max' => 100,
            'default' => 0,
            'signed' => false,
        ]);

        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint', $headers, [
            'key' => 'unsigned_bigint_field',
            'required' => false,
            'max' => 9223372036854775807,
            'default' => 0,
            'signed' => false,
        ]);

        $this->waitForAllAttributes($databaseId, $tableId);

        return [
            'databaseId' => $databaseId,
            'tableId' => $tableId,
        ];
    }

    public function testCreateNumericTypesDatabase(): void
    {
        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Numeric Types Test Database',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
    }

    public function testCreateNumericTypesTable(): void
    {
        $data = $this->setupNumericDatabaseAndTable();

        $table = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $data['databaseId'] . '/tables/' . $data['tableId'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $table['headers']['status-code']);
        $this->assertEquals($data['tableId'], $table['body']['$id']);
    }

    public function testGetIntegerAndBigIntColumns(): void
    {
        $data = $this->setupNumericDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $integerColumn = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $integerColumn['headers']['status-code']);
        $this->assertEquals('integer_field', $integerColumn['body']['key']);
        $this->assertEquals('integer', $integerColumn['body']['type']);
        $this->assertEquals(false, $integerColumn['body']['required']);
        $this->assertEquals(false, $integerColumn['body']['array']);
        $this->assertEquals(-10, $integerColumn['body']['min']);
        $this->assertEquals(10, $integerColumn['body']['max']);
        $this->assertEquals(0, $integerColumn['body']['default']);

        $bigintColumn = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $bigintColumn['headers']['status-code']);
        $this->assertEquals('bigint_field', $bigintColumn['body']['key']);

        $this->assertEquals('bigint', $bigintColumn['body']['type']);
        $this->assertEquals(false, $bigintColumn['body']['required']);
        $this->assertEquals(false, $bigintColumn['body']['array']);
        $this->assertEquals(-9007199254740991, $bigintColumn['body']['min']);
        $this->assertEquals(9007199254740991, $bigintColumn['body']['max']);
        $this->assertEquals(9007199254740000, $bigintColumn['body']['default']);
    }

    public function testGetUnsignedIntegerAndBigIntColumns(): void
    {
        $data = $this->setupNumericDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $unsignedIntColumn = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/unsigned_int_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $unsignedIntColumn['headers']['status-code']);
        $this->assertEquals('unsigned_int_field', $unsignedIntColumn['body']['key']);
        $this->assertEquals('integer', $unsignedIntColumn['body']['type']);
        $this->assertEquals(false, $unsignedIntColumn['body']['required']);
        $this->assertEquals(false, $unsignedIntColumn['body']['array']);
        $this->assertEquals(false, $unsignedIntColumn['body']['signed']);
        $this->assertEquals(0, $unsignedIntColumn['body']['min']);
        $this->assertEquals(100, $unsignedIntColumn['body']['max']);
        $this->assertEquals(0, $unsignedIntColumn['body']['default']);

        $unsignedBigintColumn = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/unsigned_bigint_field', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $unsignedBigintColumn['headers']['status-code']);
        $this->assertEquals('unsigned_bigint_field', $unsignedBigintColumn['body']['key']);
        $this->assertEquals('bigint', $unsignedBigintColumn['body']['type']);
        $this->assertEquals(false, $unsignedBigintColumn['body']['required']);
        $this->assertEquals(false, $unsignedBigintColumn['body']['array']);
        $this->assertEquals(false, $unsignedBigintColumn['body']['signed']);
        $this->assertEquals(0, $unsignedBigintColumn['body']['min']);
        $this->assertEquals(9223372036854775807, $unsignedBigintColumn['body']['max']);
        $this->assertEquals(0, $unsignedBigintColumn['body']['default']);
    }

    public function testListColumnsWithNumericTypes(): void
    {
        $data = $this->setupNumericDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $columns = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $columns['headers']['status-code']);
        $this->assertIsArray($columns['body']['columns']);
        $this->assertGreaterThan(0, $columns['body']['total']);

        $columnKeys = array_map(fn ($col) => $col['key'], $columns['body']['columns']);
        $this->assertContains('integer_field', $columnKeys);
        $this->assertContains('bigint_field', $columnKeys);
        $this->assertContains('unsigned_int_field', $columnKeys);
        $this->assertContains('unsigned_bigint_field', $columnKeys);

        $columnTypeByKey = [];
        foreach ($columns['body']['columns'] as $col) {
            $columnTypeByKey[$col['key']] = $col['type'];
        }

        $this->assertEquals('integer', $columnTypeByKey['integer_field']);
        $this->assertEquals('bigint', $columnTypeByKey['bigint_field']);
        $this->assertEquals('integer', $columnTypeByKey['unsigned_int_field']);
        $this->assertEquals('bigint', $columnTypeByKey['unsigned_bigint_field']);
    }

    public function testCreateRowWithIntegerAndBigIntTypes(): void
    {
        $data = $this->setupNumericDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'rowId' => Id::unique(),
            'data' => [
                'integer_field' => 5,
                'bigint_field' => 456,
                'unsigned_int_field' => 50,
                'unsigned_bigint_field' => 9007199254740000,
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $row['headers']['status-code']);
        $this->assertEquals(5, $row['body']['integer_field']);
        $this->assertEquals(456, $row['body']['bigint_field']);
        $this->assertEquals(50, $row['body']['unsigned_int_field']);
        $this->assertEquals(9007199254740000, $row['body']['unsigned_bigint_field']);
    }

    public function testUpdateIntegerAndBigIntColumns(): void
    {
        $data = $this->setupFreshDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Update integer column
        $updateInteger = $this->client->call(
            Client::METHOD_PATCH,
            '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer/integer_field',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
            [
                'required' => false,
                'min' => -20,
                'max' => 20,
                'default' => 3,
            ]
        );

        $this->assertEquals(200, $updateInteger['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $tableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer_field', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertEquals(-20, $column['body']['min']);
            $this->assertEquals(20, $column['body']['max']);
            $this->assertEquals(3, $column['body']['default']);
        }, 30000, 250);

        // Update bigint column
        $updateBigint = $this->client->call(
            Client::METHOD_PATCH,
            '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint/bigint_field',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ],
            [
                'required' => false,
                'min' => -999,
                'max' => 999,
                'default' => 10,
            ]
        );

        $this->assertEquals(200, $updateBigint['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $tableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint_field', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertEquals(-999, $column['body']['min']);
            $this->assertEquals(999, $column['body']['max']);
            $this->assertEquals(10, $column['body']['default']);
        }, 30000, 250);
    }

    public function testDeleteIntegerAndBigIntColumns(): void
    {
        $data = $this->setupFreshDatabaseAndTable();
        $databaseId = $data['databaseId'];
        $tableId = $data['tableId'];

        // Delete integer column
        $deleteInteger = $this->client->call(
            Client::METHOD_DELETE,
            '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer_field',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]
        );

        $this->assertEquals(204, $deleteInteger['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $tableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/integer_field', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals(404, $column['headers']['status-code']);
        }, 30000, 250);

        // Delete bigint column
        $deleteBigint = $this->client->call(
            Client::METHOD_DELETE,
            '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint_field',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]
        );

        $this->assertEquals(204, $deleteBigint['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $tableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/bigint_field', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals(404, $column['headers']['status-code']);
        }, 30000, 250);
    }
}
