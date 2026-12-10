<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Functions;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Role;

final class FunctionsConsoleClientTest extends Scope
{
    use ProjectCustom;
    use SideConsole;
    use FunctionsBase;

    protected static array $testFunctionCache = [];
    protected static array $testVariablesCache = [];

    /**
     * Setup a test function for independent tests (with static caching)
     */
    protected function setupTestFunction(): array
    {
        $cacheKey = $this->getProject()['$id'] ?? 'default';
        if (!empty(static::$testFunctionCache[$cacheKey])) {
            return static::$testFunctionCache[$cacheKey];
        }

        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'events' => [
                'users.*.create',
                'users.*.delete',
            ],
            'schedule' => '0 0 1 1 *',
            'timeout' => 10,
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);

        $functionId = $function['body']['$id'];

        static::$testFunctionCache[$cacheKey] = [
            'functionId' => $functionId,
        ];

        return static::$testFunctionCache[$cacheKey];
    }

    /**
     * Setup test variables for independent tests (with static caching)
     */
    protected function setupTestVariables(): array
    {
        $cacheKey = $this->getProject()['$id'] ?? 'default';
        if (!empty(static::$testVariablesCache[$cacheKey])) {
            return static::$testVariablesCache[$cacheKey];
        }

        $data = $this->setupTestFunction();
        $functionId = $data['functionId'];

        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => Id::unique(),
                'key' => 'APP_TEST',
                'value' => 'TESTINGVALUE',
                'secret' => false
            ]
        );

        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        $secretVariable = $this->createVariable(
            $functionId,
            [
                'variableId' => Id::unique(),
                'key' => 'APP_TEST_1',
                'value' => 'TESTINGVALUE_1',
                'secret' => true
            ]
        );

        $this->assertEquals(201, $secretVariable['headers']['status-code']);
        $secretVariableId = $secretVariable['body']['$id'];

        static::$testVariablesCache[$cacheKey] = array_merge($data, [
            'variableId' => $variableId,
            'secretVariableId' => $secretVariableId
        ]);

        return static::$testVariablesCache[$cacheKey];
    }

    public function testCreateFunction(): void
    {
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'events' => [
                'users.*.create',
                'users.*.delete',
            ],
            'schedule' => '0 0 1 1 *',
            'timeout' => 10,
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);

        $function2 = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Failure',
            'execute' => ['some-random-string'],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
        ]);

        $this->assertEquals(400, $function2['headers']['status-code']);
    }

    public function testCreateFunctionVariable(): void
    {
        // Create a new function for this test to avoid conflicts with cached data
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Variable Creation',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => Id::unique(),
                'key' => 'APP_TEST',
                'value' => 'TESTINGVALUE',
                'secret' => false
            ]
        );

        $this->assertEquals(201, $variable['headers']['status-code']);

        // test for secret variable
        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => Id::unique(),
                'key' => 'APP_TEST_1',
                'value' => 'TESTINGVALUE_1',
                'secret' => true
            ]
        );

        $this->assertEquals(201, $variable['headers']['status-code']);
        $this->assertEquals('APP_TEST_1', $variable['body']['key']);
        $this->assertEmpty($variable['body']['value']);
        $this->assertTrue($variable['body']['secret']);

        /**
         * Test for FAILURE
         */
        // Test for duplicate key
        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => Id::unique(),
                'key' => 'APP_TEST',
                'value' => 'ANOTHERTESTINGVALUE',
                'secret' => false
            ]
        );

        $this->assertEquals(409, $variable['headers']['status-code']);

        // Test for invalid variableId
        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => '!invalid-id!',
                'key' => 'INVALID_ID_KEY',
                'value' => 'value',
            ]
        );

        $this->assertEquals(400, $variable['headers']['status-code']);

        // Test for duplicate variableId
        $duplicateVariableId = Id::unique();
        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => $duplicateVariableId,
                'key' => 'DUP_ID_KEY_1',
                'value' => 'value1',
            ]
        );

        $this->assertEquals(201, $variable['headers']['status-code']);

        $duplicate = $this->createVariable(
            $functionId,
            [
                'variableId' => $duplicateVariableId,
                'key' => 'DUP_ID_KEY_2',
                'value' => 'value2',
            ]
        );

        $this->assertEquals(409, $duplicate['headers']['status-code']);

        // Test for invalid key
        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => Id::unique(),
                'key' => str_repeat("A", 256),
                'value' => 'TESTINGVALUE'
            ]
        );

        $this->assertEquals(400, $variable['headers']['status-code']);

        // Test for a key that is not a valid env var name
        foreach (['9KEY', 'MY KEY', 'MY-KEY', "TRAILING_TAB\t", "A\x00C\x00M\x00E"] as $invalidKey) {
            $variable = $this->createVariable(
                $functionId,
                [
                    'variableId' => Id::unique(),
                    'key' => $invalidKey,
                    'value' => 'TESTINGVALUE'
                ]
            );

            $this->assertEquals(400, $variable['headers']['status-code'], 'Key ' . json_encode($invalidKey) . ' should be refused');
        }

        // Test for invalid value
        $variable = $this->createVariable(
            $functionId,
            [
                'variableId' => Id::unique(),
                'key' => 'LONGKEY',
                'value' => str_repeat("#", 8193),
            ]
        );

        $this->assertEquals(400, $variable['headers']['status-code']);
    }

    public function testListVariables(): void
    {
        $data = $this->setupTestVariables();

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $data['functionId'] . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['variables']);
        $this->assertEquals(2, $response['body']['total']);
        $this->assertEquals("APP_TEST", $response['body']['variables'][0]['key']);
        $this->assertEquals("TESTINGVALUE", $response['body']['variables'][0]['value']);
        $this->assertEquals("APP_TEST_1", $response['body']['variables'][1]['key']);
        $this->assertEmpty($response['body']['variables'][1]['value']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $data['functionId'] . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::search('key', 'APP_TEST')->toString(),
            ],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertSame('general_query_invalid', $response['body']['type']);
    }

    public function testListVariablesWithLimit(): void
    {
        // Create a fresh function for this test
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test List Variables With Limit',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $variable1 = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'LIMIT_KEY_1',
            'value' => 'limit-value-1',
        ]);
        $this->assertEquals(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'LIMIT_KEY_2',
            'value' => 'limit-value-2',
        ]);
        $this->assertEquals(201, $variable2['headers']['status-code']);

        // List with limit of 1
        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
            ],
            'total' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['variables']);
        $this->assertGreaterThanOrEqual(2, $response['body']['total']);

        $this->cleanupFunction($functionId);
    }

    public function testListVariablesWithoutTotal(): void
    {
        // Create a fresh function for this test
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test List Variables Without Total',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $variable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'NO_TOTAL_KEY',
            'value' => 'no-total-value',
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);

        // List with total=false
        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'total' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($response['body']['variables']));

        $this->cleanupFunction($functionId);
    }

    public function testListVariablesCursorPagination(): void
    {
        // Create a fresh function for this test
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test List Variables Cursor Pagination',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $variable1 = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'CURSOR_KEY_1',
            'value' => 'cursor-value-1',
        ]);
        $this->assertEquals(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'CURSOR_KEY_2',
            'value' => 'cursor-value-2',
        ]);
        $this->assertEquals(201, $variable2['headers']['status-code']);

        // Get first page with limit 1
        $page1 = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
            ],
            'total' => true,
        ]);

        $this->assertEquals(200, $page1['headers']['status-code']);
        $this->assertCount(1, $page1['body']['variables']);
        $cursorId = $page1['body']['variables'][0]['$id'];

        // Get next page using cursor
        $page2 = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
                Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
            ],
            'total' => true,
        ]);

        $this->assertEquals(200, $page2['headers']['status-code']);
        $this->assertCount(1, $page2['body']['variables']);
        $this->assertNotEquals($cursorId, $page2['body']['variables'][0]['$id']);

        $this->cleanupFunction($functionId);
    }

    public function testGetVariable(): void
    {
        $data = $this->setupTestVariables();

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $data['functionId'] . '/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST", $response['body']['key']);
        $this->assertEquals("TESTINGVALUE", $response['body']['value']);

        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $data['functionId'] . '/variables/' . $data['secretVariableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_1", $response['body']['key']);
        $this->assertEmpty($response['body']['value']);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $data['functionId'] . '/variables/NON_EXISTING_VARIABLE', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateVariable(): void
    {
        // Create a fresh function and variables for this test since it modifies them
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Update Variable',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $variable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'APP_TEST',
            'value' => 'TESTINGVALUE',
            'secret' => false
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        $secretVariable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'APP_TEST_1',
            'value' => 'TESTINGVALUE_1',
            'secret' => true
        ]);
        $this->assertEquals(201, $secretVariable['headers']['status-code']);
        $secretVariableId = $secretVariable['body']['$id'];

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE',
            'value' => 'TESTINGVALUEUPDATED'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE", $response['body']['key']);
        $this->assertEquals("TESTINGVALUEUPDATED", $response['body']['value']);

        $variable = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE", $variable['body']['key']);
        $this->assertEquals("TESTINGVALUEUPDATED", $variable['body']['value']);

        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $secretVariableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE_1',
            'value' => 'TESTINGVALUEUPDATED_1'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_1", $response['body']['key']);
        $this->assertEmpty($response['body']['value']);

        $variable = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables/' . $secretVariableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_1", $variable['body']['key']);
        $this->assertEmpty($variable['body']['value']);

        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE_2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_2", $response['body']['key']);
        $this->assertEquals("TESTINGVALUEUPDATED", $response['body']['value']);

        $variable = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_2", $variable['body']['key']);
        $this->assertEquals("TESTINGVALUEUPDATED", $variable['body']['value']);

        // convert non-secret variable to secret
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE_2',
            'secret' => true
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_2", $response['body']['key']);
        $this->assertEmpty($response['body']['value']);
        $this->assertTrue($response['body']['secret']);

        $variable = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_2", $variable['body']['key']);
        $this->assertEmpty($variable['body']['value']);
        $this->assertTrue($variable['body']['secret']);

        // convert secret variable to non-secret
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE',
            'secret' => false
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */

        // Update with no parameters should fail with 400
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(400, $response['headers']['status-code']);

        // Update with only value should succeed
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'value' => 'TESTINGVALUEUPDATED_2'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $longKey = str_repeat("A", 256);
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => $longKey,
            'value' => 'TESTINGVALUEUPDATED'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $longValue = str_repeat("#", 8193);
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE',
            'value' => $longValue
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateVariableKey(): void
    {
        // Create a fresh function and variable for this test
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Update Variable Key',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $variable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'KEY_BEFORE',
            'value' => 'unchanged-value',
            'secret' => false
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update only key (key is nullable, but we provide a new key)
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'KEY_AFTER',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('KEY_AFTER', $response['body']['key']);
        $this->assertEquals('unchanged-value', $response['body']['value']);

        $this->cleanupFunction($functionId);
    }

    public function testUpdateVariableValueOnly(): void
    {
        // Create a fresh function and variable for this test
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Update Variable Value',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $variable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'UNCHANGED_KEY',
            'value' => 'value-before',
            'secret' => false
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update only value
        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'value' => 'value-after',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('UNCHANGED_KEY', $response['body']['key']);
        $this->assertEquals('value-after', $response['body']['value']);

        $this->cleanupFunction($functionId);
    }

    public function testUpdateVariableNotFound(): void
    {
        // Create a fresh function for this test
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Update Variable Not Found',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $response = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/non-existent-id', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'key' => 'NEW_KEY',
            'value' => 'new-value',
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('variable_not_found', $response['body']['type']);

        $this->cleanupFunction($functionId);
    }

    public function testDeleteVariable(): void
    {
        // Create a fresh function and variables for this test since it deletes them
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Delete Variable',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $variable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'APP_TEST',
            'value' => 'TESTINGVALUE',
            'secret' => false
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        $secretVariable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'APP_TEST_1',
            'value' => 'TESTINGVALUE_1',
            'secret' => true
        ]);
        $this->assertEquals(201, $secretVariable['headers']['status-code']);
        $secretVariableId = $secretVariable['body']['$id'];

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId . '/variables/' . $secretVariableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(0, $response['body']['variables']);
        $this->assertEquals(0, $response['body']['total']);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId . '/variables/NON_EXISTING_VARIABLE', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testVariableE2E(): void
    {
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'runtime' => 'node-22',
            'name' => 'Variable E2E Test',
            'entrypoint' => 'index.js',
            'logging' => false,
            'execute' => ['any']
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);
        $this->assertFalse($function['body']['logging']);
        $this->assertNotEmpty($function['body']['$id']);

        $functionId = $function['body']['$id'] ?? '';

        // create variable
        $variable = $this->createVariable($functionId, [
            'variableId' => Id::unique(),
            'key' => 'CUSTOM_VARIABLE',
            'value' => 'a_secret_value',
            'secret' => true,
        ]);

        $this->assertEquals(201, $variable['headers']['status-code']);
        $this->assertNotEmpty($variable['body']['$id']);
        $this->assertEquals('CUSTOM_VARIABLE', $variable['body']['key']);
        $this->assertEquals('', $variable['body']['value']);
        $this->assertEquals(true, $variable['body']['secret']);

        $deploymentId = $this->setupDeployment($functionId, [
            'entrypoint' => 'index.js',
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $this->assertNotEmpty($deploymentId);

        $execution = $this->createExecution($functionId);

        $this->assertEquals(201, $execution['headers']['status-code']);
        $this->assertEmpty($execution['body']['logs']);
        $this->assertEmpty($execution['body']['errors']);
        $body = json_decode($execution['body']['responseBody']);
        $this->assertEquals('a_secret_value', $body->CUSTOM_VARIABLE);

        $this->cleanupFunction($functionId);
    }

    public function testFunctionDownload(): void
    {
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'runtime' => 'node-22',
            'name' => 'Download Test',
            'entrypoint' => 'index.js',
            'logging' => false,
            'execute' => ['any']
        ]);

        $deploymentId = $this->setupDeployment($functionId, [
            'entrypoint' => 'index.js',
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $this->assertNotEmpty($deploymentId);

        $response = $this->getDeploymentDownload($functionId, $deploymentId, 'source');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('application/gzip', $response['headers']['content-type']);
        $this->assertGreaterThan(0, $response['headers']['content-length']);
        $this->assertGreaterThan(0, \strlen($response['body']));

        $deploymentMd5 = \md5($response['body']);

        $response = $this->getDeploymentDownload($functionId, $deploymentId, 'output');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('application/octet-stream', $response['headers']['content-type']);
        $this->assertGreaterThan(0, $response['headers']['content-length']);
        $this->assertGreaterThan(0, \strlen($response['body']));

        $buildMd5 = \md5($response['body']);

        $this->assertNotSame($deploymentMd5, $buildMd5);

        // Range bounds are inclusive and an end past the last byte is clamped to it.
        $size = \strlen($response['body']);

        $range = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . ($size - 1) . '-' . ($size + 500),
        ], $this->getHeaders()), [
            'type' => 'output',
        ]);

        $this->assertEquals(206, $range['headers']['status-code']);
        $this->assertEquals('bytes ' . ($size - 1) . '-' . ($size - 1) . '/' . $size, $range['headers']['content-range']);
        $this->assertEquals('1', $range['headers']['content-length']);
        $this->assertEquals(\substr($response['body'], -1), $range['body']);

        $rejected = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . $size . '-',
        ], $this->getHeaders()), [
            'type' => 'output',
        ]);

        $this->assertEquals(416, $rejected['headers']['status-code']);

        // A plain tar keeps its format on download, whatever the extension's casing.
        $tarPath = \sys_get_temp_dir() . '/appwrite-function-' . \uniqid('', true) . '.tar';
        Console::execute((new Command('tar'))
            ->flag('-cf')
            ->argument($tarPath)
            ->option('-C', \realpath(__DIR__ . '/../../../resources/functions/basic'))
            ->argument('.'), '', $this->stdout, $this->stderr);

        $deploymentId = $this->setupDeployment($functionId, [
            'code' => new \CURLFile($tarPath, 'application/x-tar', 'code.TAR'),
            'activate' => true,
        ]);
        \unlink($tarPath);

        $response = $this->getDeploymentDownload($functionId, $deploymentId, 'source');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('application/x-tar', $response['headers']['content-type']);
        $this->assertEquals('attachment; filename="' . $deploymentId . '-source.tar"', $response['headers']['content-disposition']);

        $this->cleanupFunction($functionId);
    }

    public function testFunctionDeploymentRetentionWithMaintenance(): void
    {
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test retention function',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'deploymentRetention' => 180
        ]);
        $this->assertNotEmpty($functionId);

        $deploymentIdActive = $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('node'),
            'activate' => true
        ]);
        $this->assertNotEmpty($deploymentIdActive);

        $deploymentIdInactive = $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('node'),
            'activate' => '0'
        ]);
        $this->assertNotEmpty($deploymentIdInactive);

        $deploymentIdInactiveOld = $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('node'),
            'activate' => '0'
        ]);
        $this->assertNotEmpty($deploymentIdInactiveOld);

        $stdout = '';
        $stderr = '';
        $timeTravel = (new Command('docker'))
            ->argument('exec')
            ->argument('appwrite')
            ->argument('task-time-travel')
            ->argument('--projectId=' . $this->getProject()['$id'])
            ->argument('--resourceType=deployment')
            ->argument('--resourceId=' . $deploymentIdInactiveOld)
            ->argument('--createdAt=2020-01-01T00:00:00Z');
        $code = Console::execute($timeTravel, '', $stdout, $stderr);
        $this->assertSame(0, $code, "Time-travel command failed with code $code: $stderr ($stdout)");

        $stdout = '';
        $stderr = '';
        $code = Console::execute((new Command('docker'))->argument('exec')->argument('appwrite')->argument('maintenance')->argument('--type=trigger'), '', $stdout, $stderr);
        $this->assertSame(0, $code, "Maintenance command failed with code $code: $stderr ($stdout)");

        $this->assertEventually(function () use ($functionId, $deploymentIdInactive) {
            $response = $this->listDeployments($functionId);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(2, $response['body']['total']);

            $function = $this->getFunction($functionId);
            $this->assertSame($deploymentIdInactive, $function['body']['latestDeploymentId']);
        });

        $this->cleanupFunction($functionId);
    }
}
