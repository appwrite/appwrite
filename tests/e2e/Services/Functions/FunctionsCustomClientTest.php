<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Functions;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Traits\WithoutHandover;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

final class FunctionsCustomClientTest extends Scope
{
    use FunctionsBase;
    use ProjectCustom;
    use SideClient;
    use WithoutHandover;

    public function testCreateFunction()
    {
        /**
         * Test for FAILURE
         */
        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'events' => [
                'users.*.create',
                'users.*.delete',
            ],
            'schedule' => '0 0 1 1 *',
            'timeout' => 10,
        ]);
        $this->assertEquals(401, $function['headers']['status-code']);


        /**
         * Test for DUPLICATE functionId
         */
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'events' => [
                'users.*.create',
                'users.*.delete',
            ],
            'timeout' => 10,
        ]);

        $response = $this->client->call(Client::METHOD_POST, '/functions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'functionId' => $functionId,
            'name' => 'Test',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'events' => [
                'users.*.create',
                'users.*.delete',
            ],
            'timeout' => 10,
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
    }

    public function testCreateExecution()
    {
        /**
         * Test for SUCCESS
         */
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'events' => [
                'users.*.create',
                'users.*.delete',
            ],
            'timeout' => 10,
        ]);
        $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $this->assertSyncExecutionStatus($functionId);

        // Deny create async execution as guest
        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'async' => true,
        ]);
        $this->assertEquals(401, $execution['headers']['status-code']);

        // Allow create async execution as user
        $execution = $this->createExecution($functionId, [
            'async' => true,
        ]);
        $this->assertEquals(202, $execution['headers']['status-code']);

        $this->cleanupFunction($functionId);
    }

    public function testCreateCustomExecution(): array
    {
        /**
         * Test for SUCCESS
         */
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $deploymentId = $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $execution = $this->createExecution($functionId, [
            'body' => 'foobar',
            'async' => 'false'
        ]);
        $output = $this->executionOutput($execution);
        $this->assertEquals(201, $execution['headers']['status-code']);

        $this->assertNotEmpty($execution['body']['responseHeaders']);

        $executionIdHeader = null;
        foreach ($execution['body']['responseHeaders'] as $header) {
            if ($header['name'] === 'x-appwrite-execution-id') {
                $executionIdHeader = $header['value'];
                break;
            }
        }
        $this->assertNotEmpty($executionIdHeader);
        $this->assertEquals($execution['body']['$id'], $executionIdHeader);

        $this->assertEquals(200, $execution['body']['responseStatusCode']);
        $this->assertGreaterThan(0, $execution['body']['duration']);
        $this->assertEquals('completed', $execution['body']['status']);
        $this->assertEquals($functionId, $output['APPWRITE_FUNCTION_ID']);
        $this->assertEquals('Test', $output['APPWRITE_FUNCTION_NAME']);
        $this->assertEquals($deploymentId, $output['APPWRITE_FUNCTION_DEPLOYMENT']);
        $this->assertEquals('http', $output['APPWRITE_FUNCTION_TRIGGER']);
        $this->assertEquals('Node.js', $output['APPWRITE_FUNCTION_RUNTIME_NAME']);
        $this->assertEquals('22', $output['APPWRITE_FUNCTION_RUNTIME_VERSION']);
        $this->assertEquals(APP_VERSION_STABLE, $output['APPWRITE_VERSION']);
        $this->assertEquals(System::getEnv('_APP_REGION', 'default'), $output['APPWRITE_REGION']);
        $this->assertEquals('', $output['APPWRITE_FUNCTION_EVENT']);
        $this->assertEquals('foobar', $output['APPWRITE_FUNCTION_DATA']);
        $this->assertEquals($this->getUser()['$id'], $output['APPWRITE_FUNCTION_USER_ID']);
        $this->assertNotEmpty($output['APPWRITE_FUNCTION_JWT']);
        $this->assertEquals($this->getProject()['$id'], $output['APPWRITE_FUNCTION_PROJECT_ID']);

        $executionId = $execution['body']['$id'] ?? '';
        $this->assertNotEmpty($output['APPWRITE_FUNCTION_EXECUTION_ID']);
        $this->assertEquals($executionId, $output['APPWRITE_FUNCTION_EXECUTION_ID']);
        $this->assertNotEmpty($output['APPWRITE_FUNCTION_CLIENT_IP']);

        $execution = $this->createExecution($functionId, [
            'body' => 'foobar',
            'async' => true
        ]);
        $this->assertEquals(202, $execution['headers']['status-code']);
        $this->assertNotEmpty($execution['body']['$id']);

        $asyncId = $execution['body']['$id'];
        $this->assertEventually(function () use ($functionId, $asyncId) {
            $execution = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/executions/' . $asyncId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertSame(200, $execution['headers']['status-code']);
            $this->assertSame('completed', $execution['body']['status']);
            $logs = (string) $execution['body']['logs'];
            $marker = 'client-ip-is-';
            $this->assertStringContainsString($marker, $logs);
            $line = \explode("\n", \substr($logs, \strpos($logs, $marker) + \strlen($marker)), 2)[0];
            $this->assertNotSame('', $line);
        }, 60000, 500);

        return [
            'functionId' => $functionId
        ];
    }

    public function testCreateCustomExecutionGuest()
    {
        /**
         * Test for SUCCESS
         */
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test guest execution',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'vars' => [
                'funcKey1' => 'funcValue1',
                'funcKey2' => 'funcValue2',
                'funcKey3' => 'funcValue3',
            ],
            'timeout' => 10,
        ]);
        $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'data' => 'foobar',
            'async' => true,
        ]);
        $this->assertEquals(202, $execution['headers']['status-code']);

        // Only the body describes the execution, and a queued one is answered in JSON.
        // Rust's create_execution.rs holds the same.
        foreach ([
            '' => 'application/json, text/plain, */*',
            '?body=other&path=/other&method=GET&headers[x-other]=1&functionId=other' => 'application/json',
            '?project[]=other' => 'multipart/form-data',
        ] as $query => $accept) {
            $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions' . $query, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'accept' => $accept,
            ], [
                'async' => true,
                'path' => '/sent',
                'method' => 'PUT',
            ]);
            $this->assertSame(202, $execution['headers']['status-code'], $query);
            $this->assertStringStartsWith('application/json', $execution['headers']['content-type']);
            $this->assertSame($functionId, $execution['body']['resourceId']);
            $this->assertSame('/sent', $execution['body']['requestPath']);
            $this->assertSame('PUT', $execution['body']['requestMethod']);
        }
    }

    public function testCreateExecutionReservedHeaderSpoof()
    {
        /**
         * Test for FAILURE
         */
        $functionId = $this->setupFunction([
            'functionId' => ID::unique(),
            'name' => 'Test reserved header spoof',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);

        try {
            foreach ([
                [
                    'X-Appwrite-User-Id' => 'impersonated-user',
                    'X-Appwrite-Trigger' => 'event',
                ],
                [
                    'X-APPWRITE-USER-ID' => 'impersonated-user',
                    'X-APPWRITE-TRIGGER' => 'event',
                ],
            ] as $headers) {
                $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], [
                    'async' => false,
                    'method' => 'GET',
                    'path' => '/',
                    'headers' => $headers,
                ]);

                $this->assertSame(400, $execution['headers']['status-code']);
                $this->assertSame('general_argument_invalid', $execution['body']['type']);
            }
        } finally {
            $this->cleanupFunction($functionId);
        }
    }

    public function testCreateExecutionNoDeployment()
    {
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'execute' => [],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);

        $execution = $this->createExecution($functionId, [
            'async' => true
        ]);
        $this->assertEquals(404, $execution['headers']['status-code']);
    }

    public function testSynchronousExecution()
    {
        /**
         * Test for SUCCESS
         */
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test synchronous execution',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $deploymentId = $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $execution = $this->createExecution($functionId, [
            'body' => 'foobar',
            // Testing default value, should be 'async' => 'false'
        ]);
        $output = $this->executionOutput($execution);
        $this->assertEquals(201, $execution['headers']['status-code']);
        $this->assertEquals('completed', $execution['body']['status']);
        $this->assertEquals(200, $execution['body']['responseStatusCode']);
        $this->assertEquals($functionId, $output['APPWRITE_FUNCTION_ID']);
        $this->assertEquals('Test synchronous execution', $output['APPWRITE_FUNCTION_NAME']);
        $this->assertEquals($deploymentId, $output['APPWRITE_FUNCTION_DEPLOYMENT']);
        $this->assertEquals('http', $output['APPWRITE_FUNCTION_TRIGGER']);
        $this->assertEquals('Node.js', $output['APPWRITE_FUNCTION_RUNTIME_NAME']);
        $this->assertEquals('22', $output['APPWRITE_FUNCTION_RUNTIME_VERSION']);
        $this->assertEquals(APP_VERSION_STABLE, $output['APPWRITE_VERSION']);
        $this->assertEquals(System::getEnv('_APP_REGION', 'default'), $output['APPWRITE_REGION']);
        $this->assertEquals('', $output['APPWRITE_FUNCTION_EVENT']);
        $this->assertEquals('foobar', $output['APPWRITE_FUNCTION_DATA']);
        $this->assertEquals($this->getUser()['$id'], $output['APPWRITE_FUNCTION_USER_ID']);
        $this->assertNotEmpty($output['APPWRITE_FUNCTION_JWT']);
        $this->assertEquals($this->getProject()['$id'], $output['APPWRITE_FUNCTION_PROJECT_ID']);
        // Client should never see logs and errors
        $this->assertEmpty($execution['body']['logs']);
        $this->assertEmpty($execution['body']['errors']);

        $this->cleanupFunction($functionId);
    }

    public function testCreateExecutionWithJWT()
    {
        /**
         * Test for SUCCESS
         */
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test JWT execution',
            'execute' => [Role::user($this->getUser()['$id'])->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);
        $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $token = $this->client->call(Client::METHOD_POST, '/account/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $jwt = $token['body']['jwt'];

        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]);
        $output = json_decode($execution['body']['responseBody'], true);
        $this->assertEquals(201, $execution['headers']['status-code']);
        $this->assertEquals($jwt, $output['APPWRITE_FUNCTION_JWT']);

        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ], [
            'async' => true,
        ]);
        $this->assertEquals(202, $execution['headers']['status-code']);
        $executionId = $execution['body']['$id'];

        // Async executions do not store the response body, so read the forwarded JWT from the logs
        $this->assertEventually(function () use ($functionId, $executionId, $jwt) {
            $execution = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/executions/' . $executionId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertStringContainsString('user-jwt-is-' . $jwt, (string) ($execution['body']['logs'] ?? ''));
        }, 60000, 500);

        // A key beside the session or the JWT leaves the execution with the session's user
        $userId = $this->getUser()['$id'];
        foreach ([['x-appwrite-session' => $this->getUser()['session']], ['x-appwrite-jwt' => $jwt]] as $caller) {
            $execution = $this->clientWithoutHandover()->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $caller), [
                'async' => true,
            ]);
            $this->assertEquals(202, $execution['headers']['status-code']);
            $this->assertEquals([Permission::read(Role::user($userId))], $execution['body']['$permissions']);
            $executionId = $execution['body']['$id'];

            $this->assertEventually(function () use ($functionId, $executionId, $userId) {
                $execution = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/executions/' . $executionId, [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ]);
                $logs = (string) ($execution['body']['logs'] ?? '');
                $this->assertStringContainsString('user-is-' . $userId, $logs);
                $token = \explode('.', \explode('user-jwt-is-', $logs, 2)[1] ?? '')[1] ?? '';
                $this->assertEquals($userId, \json_decode(\base64_decode(\strtr($token, '-_', '+/')), true)['userId'] ?? '');
            }, 60000, 500);
        }

        $this->cleanupFunction($functionId);
    }

    public function testNonOverrideOfHeaders()
    {
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js'
        ]);
        $this->setupDeployment($functionId, [
            'entrypoint' => 'index.js',
            'code' => $this->packageFunction('basic'),
            'activate' => true
        ]);

        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'x-appwrite-event' => "OVERRIDDEN",
            'x-appwrite-trigger' => "OVERRIDDEN",
            'x-appwrite-user-id' => "OVERRIDDEN",
            'x-appwrite-user-jwt' => "OVERRIDDEN",
        ]);

        $output = $this->executionOutput($execution);
        $this->assertNotEquals('OVERRIDDEN', $output['APPWRITE_FUNCTION_JWT']);
        $this->assertNotEquals('OVERRIDDEN', $output['APPWRITE_FUNCTION_EVENT']);
        $this->assertNotEquals('OVERRIDDEN', $output['APPWRITE_FUNCTION_TRIGGER']);
        $this->assertNotEquals('OVERRIDDEN', $output['APPWRITE_FUNCTION_USER_ID']);


        $this->cleanupFunction($functionId);
    }

    public function testListTemplates()
    {
        $this->useRust();

        /**
         * Test for SUCCESS
         */
        // List all templates
        $templates = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertGreaterThan(0, $templates['body']['total']);
        $this->assertIsArray($templates['body']['templates']);

        /**
         * Test for SUCCESS with total=false
         */
        $templatesWithIncludeTotalFalse = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'total' => false
        ]);

        $this->assertEquals(200, $templatesWithIncludeTotalFalse['headers']['status-code']);
        $this->assertIsArray($templatesWithIncludeTotalFalse['body']);
        $this->assertIsArray($templatesWithIncludeTotalFalse['body']['templates']);
        $this->assertIsInt($templatesWithIncludeTotalFalse['body']['total']);
        $this->assertSame(0, $templatesWithIncludeTotalFalse['body']['total']);
        $this->assertGreaterThan(0, count($templatesWithIncludeTotalFalse['body']['templates']));

        foreach ($templates['body']['templates'] as $template) {
            $this->assertArrayHasKey('name', $template);
            $this->assertArrayHasKey('id', $template);
            $this->assertArrayHasKey('icon', $template);
            $this->assertArrayHasKey('tagline', $template);
            $this->assertArrayHasKey('useCases', $template);
            $this->assertArrayHasKey('vcsProvider', $template);
            $this->assertArrayHasKey('runtimes', $template);
            $this->assertArrayHasKey('variables', $template);
        }

        // List templates with pagination
        $templatesOffset = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
                Query::offset(2)->toString(),
            ],
        ]);
        $this->assertEquals(200, $templatesOffset['headers']['status-code']);
        $this->addToAssertionCount(1);
        $this->assertEquals($templates['body']['templates'][2]['id'], $templatesOffset['body']['templates'][0]['id']);

        // List templates with filters
        $templates = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::containsAny('useCases', ['starter', 'ai'])->toString(),
                Query::containsAny('runtimes', ['node-22'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertGreaterThanOrEqual(3, $templates['body']['total']);
        $this->assertIsArray($templates['body']['templates']);
        foreach ($templates['body']['templates'] as $template) {
            $this->assertContains($template['useCases'][0], ['starter', 'ai']);
        }
        $this->assertArrayHasKey('runtimes', $templates['body']['templates'][0]);

        foreach ($templates['body']['templates'] as $template) {
            $this->assertThat(
                \array_column($template['runtimes'], 'name'),
                $this->logicalOr(
                    $this->containsEqual('node-22'),
                ),
            );
        }

        // List templates with pagination and filters
        $templates = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::containsAny('useCases', ['databases'])->toString(),
                Query::containsAny('runtimes', ['node-22'])->toString(),
                Query::limit(5)->toString(),
                Query::offset(2)->toString(),
            ],
        ]);

        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertCount(5, $templates['body']['templates']);
        $this->assertIsArray($templates['body']['templates']);
        $this->assertArrayHasKey('runtimes', $templates['body']['templates'][0]);

        foreach ($templates['body']['templates'] as $template) {
            $this->assertContains($template['useCases'][0], ['databases']);
        }

        $this->assertContains('node-22', array_column($templates['body']['templates'][0]['runtimes'], 'name'));

        // Alert templates subscribe to the alert events and stay private
        $templates = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::containsAny('useCases', ['monitoring'])->toString(),
            ],
        ]);
        $this->assertSame(200, $templates['headers']['status-code']);
        $alertTemplates = \array_column($templates['body']['templates'], null, 'id');
        $this->assertArrayHasKey('alerts-to-chat', $alertTemplates);
        $this->assertArrayHasKey('pause-on-usage-spike', $alertTemplates);
        foreach ($alertTemplates as $template) {
            $this->assertSame(['monitoring'], $template['useCases']);
            $this->assertSame([], $template['permissions']);
            $this->assertContains('monitors.*.alerts.*.create', $template['events']);
        }
        $this->assertSame(['monitors.*.alerts.*.create', 'monitors.*.alerts.*.update'], $alertTemplates['alerts-to-chat']['events']);
        $this->assertSame([], $alertTemplates['alerts-to-chat']['scopes']);
        $this->assertSame(['functions.read', 'functions.write', 'sites.read', 'sites.write'], $alertTemplates['pause-on-usage-spike']['scopes']);

        /**
         * Test for FAILURE
         */
        // List templates with a field that is not queryable
        $templates = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('score', [1])->toString(),
            ],
        ]);
        $this->assertEquals(400, $templates['headers']['status-code']);

        // List templates after an unknown cursor
        $templates = $this->client->call(Client::METHOD_GET, '/functions/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);
        $this->assertEquals(400, $templates['headers']['status-code']);
    }

    public function testListTemplatesWithOldParams(): void
    {
        $this->useRust();

        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '2.8.0',
        ], $this->getHeaders());

        $all = $this->client->call(Client::METHOD_GET, '/functions/templates', $headers, [
            'useCases' => ['starter'],
            'runtimes' => ['node-22'],
        ]);
        $this->assertSame(200, $all['headers']['status-code']);
        $this->assertGreaterThan(0, $all['body']['total']);
        foreach ($all['body']['templates'] as $template) {
            $this->assertContains('starter', $template['useCases']);
            $this->assertContains('node-22', \array_column($template['runtimes'], 'name'));
        }

        $page = $this->client->call(Client::METHOD_GET, '/functions/templates', $headers, [
            'limit' => 1,
            'offset' => 1,
        ]);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertCount(1, $page['body']['templates']);

        $first = $this->client->call(Client::METHOD_GET, '/functions/templates', $headers, ['limit' => 2]);
        $this->assertSame($first['body']['templates'][1]['id'], $page['body']['templates'][0]['id']);
    }

    public function testGetTemplate()
    {
        $this->useRust();

        /**
         * Test for SUCCESS
         */
        $template = $this->getTemplate('query-neo4j-auradb');
        $this->assertEquals(200, $template['headers']['status-code']);
        $this->assertIsArray($template['body']);
        $this->assertEquals('query-neo4j-auradb', $template['body']['id']);
        $this->assertEquals('Query Neo4j AuraDB', $template['body']['name']);
        $this->assertEquals('icon-neo4j', $template['body']['icon']);
        $this->assertEquals('Graph database with focus on relations between data.', $template['body']['tagline']);
        $this->assertEquals(['databases'], $template['body']['useCases']);
        $this->assertEquals('github', $template['body']['vcsProvider']);
        $this->assertIsArray($template['body']['runtimes']);
        $this->assertIsArray($template['body']['scopes']);

        /**
         * Test for FAILURE
         */
        $template = $this->getTemplate('invalid-template-id');
        $this->assertEquals(404, $template['headers']['status-code']);
    }

    /**
     * Test that event-triggered functions work when the triggering request
     * comes from a client SDK (session auth) that doesn't have permission
     * to read the functions collection.
     */
    public function testEventTriggerWithClientAuth()
    {
        $functionId = $this->setupFunction([
            'functionId' => Id::unique(),
            'name' => 'Test Client Event Trigger',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'events' => [
                'databases.*.collections.*.documents.*.create',
            ],
            'timeout' => 15,
        ]);

        $this->setupDeployment($functionId, [
            'code' => $this->packageFunction('event-handler'),
            'activate' => true
        ]);

        $database = $this->client->call(Client::METHOD_POST, '/databases', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Test Database',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::users()),
            ],
            'documentSecurity' => false,
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $attribute = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'key' => 'name',
            'size' => 255,
            'required' => false,
        ]);
        $this->assertEquals(202, $attribute['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $attr = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(200, $attr['headers']['status-code']);
            $this->assertEquals('available', $attr['body']['status']);
        }, 30_000, 500);

        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => ['name' => 'Test Document'],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);

        $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->cleanupFunction($functionId);
    }
}
