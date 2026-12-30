<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Sites;

use Ahc\Jwt\JWT;
use Appwrite\Auth\Key;
use Appwrite\Auth\SigningKey;
use Appwrite\Deployment\Deployments;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Compute\Specification;
use Appwrite\Tests\Retry;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\System\System;

final class SitesCustomServerTest extends Scope
{
    use SitesBase;
    use ProjectCustom;
    use SideServer;

    private function waitForSiteLog(string $siteId, string $requestPath): array
    {
        $logs = [];
        $start = \time();

        while (\time() - $start < 120) {
            $logs = $this->listLogs($siteId, [
                Query::orderDesc('$createdAt')->toString(),
                Query::equal('requestPath', [$requestPath])->toString(),
                Query::limit(1)->toString(),
            ]);

            if (!empty($logs['body']['executions'][0]['logs']) && !empty($logs['body']['executions'][0]['errors'])) {
                return $logs['body']['executions'][0];
            }

            \usleep(500000);
        }

        $this->assertNotEmpty($logs['body']['executions'] ?? [], 'Site execution log was not available within timeout');
        $this->assertNotEmpty($logs['body']['executions'][0]['logs'] ?? '', 'Site execution log content was not populated within timeout');

        return $logs['body']['executions'][0];
    }

    public function testSSRLogsPersistAndCanBeManaged(): void
    {
        $siteId = '';

        try {
            $siteId = $this->setupSite([
                'siteId' => Id::unique(),
                'name' => 'SSR site logs',
                'framework' => 'astro',
                'adapter' => 'ssr',
                'buildRuntime' => 'node-22',
                'outputDirectory' => './dist',
                'buildCommand' => 'npm run build',
                'installCommand' => 'npm ci',
                'fallbackFile' => '',
            ]);

            $this->setupSiteDomain($siteId);

            $deploymentId = $this->setupDeployment($siteId, [
                'code' => $this->packageSite('astro'),
                'activate' => 'true',
            ]);

            $proxyClient = new Client();
            $proxyClient->setEndpoint('http://' . $this->getSiteDomain($siteId));

            $this->assertEventually(function () use ($proxyClient) {
                $response = $proxyClient->call(Client::METHOD_GET, '/logs-inline');
                $this->assertEquals(200, $response['headers']['status-code']);
            });

            $log = $this->waitForSiteLog($siteId, '/logs-inline');
            $this->assertEquals($deploymentId, $log['deploymentId']);
            $this->assertEquals('GET', $log['requestMethod']);
            $this->assertStringContainsString('Log1', (string) $log['logs']);
            $this->assertStringContainsString('Error1', (string) $log['errors']);

            $logId = $log['$id'];
            $stored = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/logs/' . $logId, \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals(200, $stored['headers']['status-code']);

            $deleted = $this->client->call(Client::METHOD_DELETE, '/sites/' . $siteId . '/logs/' . $logId, \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals(204, $deleted['headers']['status-code']);
        } finally {
            if ($siteId !== '') {
                $this->cleanupSite($siteId);
            }
        }
    }

    public function testSiteClientIp(): void
    {
        $siteId = '';

        try {
            $siteId = $this->setupSite([
                'siteId' => Id::unique(),
                'name' => 'SSR site client IP',
                'framework' => 'astro',
                'adapter' => 'ssr',
                'buildRuntime' => 'node-22',
                'outputDirectory' => './dist',
                'buildCommand' => 'npm run build',
                'installCommand' => 'npm ci',
                'fallbackFile' => '',
            ]);

            $this->setupSiteDomain($siteId);

            $this->setupDeployment($siteId, [
                'code' => $this->packageSite('astro'),
                'activate' => 'true',
            ]);

            $proxyClient = new Client();
            $proxyClient->setEndpoint('http://' . $this->getSiteDomain($siteId));

            $this->assertEventually(function () use ($proxyClient) {
                $response = $proxyClient->call(Client::METHOD_GET, '/client-ip', [
                    'x-forwarded-for' => '203.0.113.9',
                    'x-appwrite-client-ip' => '198.51.100.1',
                    'x-appwrite-country-code' => 'XX',
                    'x-appwrite-continent-eu' => 'true',
                ]);
                $this->assertEquals(200, $response['headers']['status-code']);
                $this->assertEquals('203.0.113.9', $response['body']['ip']);
                // 203.0.113.0/24 is reserved for documentation, so it has no geo record.
                $this->assertNull($response['body']['countryCode']);
                $this->assertEquals('false', $response['body']['continentEu']);
            });
        } finally {
            if ($siteId !== '') {
                $this->cleanupSite($siteId);
            }
        }
    }

    public function testListSpecs(): void
    {
        $specifications = $this->listSpecifications(['type' => 'runtimes']);
        $this->assertEquals(200, $specifications['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, $specifications['body']['total']);
        $this->assertArrayHasKey(0, $specifications['body']['specifications']);
        $this->assertArrayHasKey(1, $specifications['body']['specifications']);
        $this->assertArrayHasKey('memory', $specifications['body']['specifications'][0]);
        $this->assertArrayHasKey('cpus', $specifications['body']['specifications'][0]);
        $this->assertArrayHasKey('enabled', $specifications['body']['specifications'][0]);
        $this->assertArrayHasKey('slug', $specifications['body']['specifications'][0]);
        $this->assertArrayHasKey('memory', $specifications['body']['specifications'][1]);
        $this->assertArrayHasKey('cpus', $specifications['body']['specifications'][1]);
        $this->assertArrayHasKey('enabled', $specifications['body']['specifications'][1]);
        $this->assertArrayHasKey('slug', $specifications['body']['specifications'][1]);

        $buildSpecifications = $this->listSpecifications(['type' => 'builds']);
        $this->assertEquals(200, $buildSpecifications['headers']['status-code']);
        $this->assertEquals($specifications['body']['total'], $buildSpecifications['body']['total']);
        $buildSpecification = $this->getEnabledSpecification($buildSpecifications['body']['specifications']);

        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Specs site',
            'siteId' => Id::unique(),
            'buildSpecification' => $buildSpecification,
            'runtimeSpecification' => $specifications['body']['specifications'][1]['slug'],
        ]);
        $this->assertEquals(201, $site['headers']['status-code']);
        $this->assertEquals($buildSpecification, $site['body']['buildSpecification']);
        $this->assertEquals($specifications['body']['specifications'][1]['slug'], $site['body']['runtimeSpecification']);

        $site = $this->getSite($site['body']['$id']);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($buildSpecification, $site['body']['buildSpecification']);
        $this->assertEquals($specifications['body']['specifications'][1]['slug'], $site['body']['runtimeSpecification']);

        $this->cleanupSite($site['body']['$id']);

        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Specs site',
            'siteId' => Id::unique(),
            'buildSpecification' => 'cheap-please'
        ]);
        $this->assertEquals(400, $site['headers']['status-code']);

        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Specs site',
            'siteId' => Id::unique(),
            'runtimeSpecification' => 'cheap-please'
        ]);
        $this->assertEquals(400, $site['headers']['status-code']);
    }

    public function testCreateSite(): void
    {
        $buildSpecifications = $this->listSpecifications(['type' => 'builds']);
        $buildSpecification = $this->getEnabledSpecification($buildSpecifications['body']['specifications']);

        /**
         * Test for SUCCESS
         */
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'buildSpecification' => $buildSpecification,
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'description' => 'Site created via E2E test',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $siteId = $site['body']['$id'] ?? '';

        $dateValidator = new DateTimeValidator();
        $this->assertEquals(201, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);
        $this->assertEquals('Test Site', $site['body']['name']);
        $this->assertSame('Site created via E2E test', $site['body']['description']);
        $this->assertEquals('other', $site['body']['framework']);
        $this->assertEquals(true, $dateValidator->isValid($site['body']['$createdAt']));
        $this->assertEquals(true, $dateValidator->isValid($site['body']['$updatedAt']));
        $this->assertEquals('node-22', $site['body']['buildRuntime']);
        $this->assertEquals($buildSpecification, $site['body']['buildSpecification']);
        $this->assertEquals(null, $site['body']['fallbackFile']);
        $this->assertEquals('./', $site['body']['outputDirectory']);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertSame('Site created via E2E test', $site['body']['description']);

        $variable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'siteKey1',
            'value' => 'siteValue1',
        ]);
        $variable2 = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'siteKey2',
            'value' => 'siteValue2',
        ]);
        $variable3 = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'siteKey3',
            'value' => 'siteValue3',
        ]);

        $this->assertEquals(201, $variable['headers']['status-code']);
        $this->assertEquals(201, $variable2['headers']['status-code']);
        $this->assertEquals(201, $variable3['headers']['status-code']);

        /**
         * Test for FAILURE
         * Reject buildRuntime values outside _APP_SITES_RUNTIMES (static-1,node-22 in test env).
         */
        $site = $this->createSite([
            'buildRuntime' => 'node-24',
            'framework' => 'other',
            'name' => 'Unsupported Runtime Site',
            'siteId' => Id::unique(),
        ]);

        $this->assertEquals(400, $site['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $site['body']['type']);
        $this->assertStringContainsString('Runtime "node-24" is not supported', (string) $site['body']['message']);

        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Test Site',
            'description' => \str_repeat('a', 1025),
            'siteId' => ID::unique(),
        ]);

        $this->assertEquals(400, $site['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $site['body']['type']);

        $this->cleanupSite($siteId);
    }

    public function testConsoleAvailabilityEndpoint(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Test Site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);

        $this->assertNotEmpty($siteId);

        $domain = $this->setupSiteDomain($siteId);

        $response = $this->client->call(Client::METHOD_GET, '/console/resources', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'type' => 'rules',
            'value' => $domain,
        ]);

        $this->assertEquals(409, $response['headers']['status-code']); // domain unavailable

        $nonExistingDomain = "non-existent-subdomain.sites.localhost";

        $response = $this->client->call(Client::METHOD_GET, '/console/resources', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'type' => 'rules',
            'value' => $nonExistingDomain,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']); // domain available

        $this->cleanupSite($siteId);

        $this->assertEventually(function () use ($siteId) {
            $rule = $this->client->call(Client::METHOD_GET, '/proxy/rules', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::equal('deploymentResourceId', [$siteId])->toString()
                ]
            ]);

            $this->assertEquals(200, $rule['headers']['status-code']);
            $this->assertEquals(0, $rule['body']['total']);
        }, 5000, 500);

        $response = $this->client->call(Client::METHOD_GET, '/console/resources', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'type' => 'rules',
            'value' => $domain,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']); // domain available as site is deleted
    }

    public function testProjectUserCannotReadRules(): void
    {
        $projectId = $this->getProject()['$id'];

        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Test Site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);

        $sitesDomain = \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0];
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/site', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'domain' => Id::unique() . '.' . $sitesDomain,
            'siteId' => $siteId,
        ]);
        $this->assertSame(201, $rule['headers']['status-code']);
        $ruleId = $rule['body']['$id'];

        $email = 'rules-reader-' . Id::unique() . '@localhost.test';
        $account = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $userHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ];

        // Test for FAILURE
        $rules = $this->client->call(Client::METHOD_GET, '/proxy/rules', $userHeaders);
        $this->assertSame(401, $rules['headers']['status-code']);
        $this->assertArrayNotHasKey('rules', $rules['body']);

        $read = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, $userHeaders);
        $this->assertSame(401, $read['headers']['status-code']);
        $this->assertArrayNotHasKey('domain', $read['body']);

        // Test for SUCCESS
        $read = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertSame($rule['body']['domain'], $read['body']['domain']);

        $this->cleanupSite($siteId);
    }

    public function testVariablesIsolatedFromFunction(): void
    {
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
            'functionId' => Id::unique(),
            'name' => 'Isolated Function',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
        ]);
        $this->assertSame(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $site = $this->client->call(Client::METHOD_POST, '/sites', $headers, [
            'siteId' => Id::unique(),
            'name' => 'Isolated Site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);
        $this->assertSame(201, $site['headers']['status-code']);
        $siteId = $site['body']['$id'];

        $functionVariable = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/variables', $headers, [
            'variableId' => Id::unique(),
            'key' => 'FUNCTION_ONLY',
            'value' => 'function-value',
        ]);
        $this->assertSame(201, $functionVariable['headers']['status-code']);

        $siteVariable = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/variables', $headers, [
            'variableId' => Id::unique(),
            'key' => 'SITE_ONLY',
            'value' => 'site-value',
        ]);
        $this->assertSame(201, $siteVariable['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $site = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId, $headers);
        $this->assertSame(200, $site['headers']['status-code']);
        $this->assertSame(['SITE_ONLY'], \array_column($site['body']['vars'], 'key'), 'Site get returned variables of another resource');

        $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, $headers);
        $this->assertSame(200, $function['headers']['status-code']);
        $this->assertSame(['FUNCTION_ONLY'], \array_column($function['body']['vars'], 'key'), 'Function get returned variables of another resource');

        $variables = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/variables', $headers);
        $this->assertSame(200, $variables['headers']['status-code']);
        $this->assertSame(['SITE_ONLY'], \array_column($variables['body']['variables'], 'key'));

        $variables = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/variables', $headers);
        $this->assertSame(200, $variables['headers']['status-code']);
        $this->assertSame(['FUNCTION_ONLY'], \array_column($variables['body']['variables'], 'key'));

        $sites = $this->client->call(Client::METHOD_GET, '/sites', $headers);
        $this->assertSame(200, $sites['headers']['status-code']);
        $this->assertSame(1, $sites['body']['total']);
        $this->assertSame(['SITE_ONLY'], \array_column($sites['body']['sites'][0]['vars'], 'key'), 'Site list leaked a function variable or dropped its own');

        $functions = $this->client->call(Client::METHOD_GET, '/functions', $headers);
        $this->assertSame(200, $functions['headers']['status-code']);
        $this->assertSame(1, $functions['body']['total']);
        $this->assertSame(['FUNCTION_ONLY'], \array_column($functions['body']['functions'][0]['vars'], 'key'), 'Function list leaked a site variable or dropped its own');
    }

    public function testVariables(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $siteId = $site['body']['$id'] ?? '';

        $this->assertEquals(201, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);
        $this->assertEquals('Test Site', $site['body']['name']);

        $variable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'siteKey1',
            'value' => 'siteValue1',
            'secret' => false,
        ]);

        $this->assertEquals(201, $variable['headers']['status-code']);
        $this->assertNotEmpty($variable['body']['$id']);
        $this->assertEquals('siteKey1', $variable['body']['key']);
        $this->assertEquals('siteValue1', $variable['body']['value']);
        $this->assertEquals(false, $variable['body']['secret']);

        $variable2 = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'siteKey2',
            'value' => 'siteValue2',
            'secret' => false,
        ]);

        $this->assertEquals(201, $variable2['headers']['status-code']);
        $this->assertNotEmpty($variable2['body']['$id']);
        $this->assertEquals('siteKey2', $variable2['body']['key']);
        $this->assertEquals('siteValue2', $variable2['body']['value']);
        $this->assertEquals(false, $variable2['body']['secret']);

        $secretVariable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'siteKey3',
            'value' => 'siteValue3',
            'secret' => true,
        ]);

        $this->assertEquals(201, $secretVariable['headers']['status-code']);
        $this->assertNotEmpty($secretVariable['body']['$id']);
        $this->assertEquals('siteKey3', $secretVariable['body']['key']);
        $this->assertEquals('', $secretVariable['body']['value']);
        $this->assertEquals(true, $secretVariable['body']['secret']);

        // A key that is not a valid env var name is refused
        foreach (['9KEY', 'MY KEY', 'MY-KEY', "TRAILING_TAB\t", "A\x00C\x00M\x00E"] as $invalidKey) {
            $invalidVariable = $this->createVariable($siteId, [
                'variableId' => Id::unique(),
                'key' => $invalidKey,
                'value' => 'siteValue',
            ]);

            $this->assertEquals(400, $invalidVariable['headers']['status-code'], 'Key ' . json_encode($invalidKey) . ' should be refused');
        }

        $variable = $this->getVariable($siteId, $variable['body']['$id']);

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertNotEmpty($variable['body']['$id']);
        $this->assertEquals('siteKey1', $variable['body']['key']);
        $this->assertEquals('siteValue1', $variable['body']['value']);
        $this->assertEquals(false, $variable['body']['secret']);

        $secretVariable = $this->getVariable($siteId, $secretVariable['body']['$id']);

        $this->assertEquals(200, $secretVariable['headers']['status-code']);
        $this->assertNotEmpty($secretVariable['body']['$id']);
        $this->assertEquals('siteKey3', $secretVariable['body']['key']);
        $this->assertEquals('', $secretVariable['body']['value']);
        $this->assertEquals(true, $secretVariable['body']['secret']);

        $variable = $this->updateVariable($siteId, $variable['body']['$id'], [
            'key' => 'siteKey1Updated',
            'value' => 'siteValue1Updated',
        ]);

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertNotEmpty($variable['body']['$id']);
        $this->assertEquals('siteKey1Updated', $variable['body']['key']);
        $this->assertEquals('siteValue1Updated', $variable['body']['value']);
        $this->assertEquals(false, $variable['body']['secret']);

        $variable = $this->updateVariable($siteId, $variable['body']['$id'], [
            'key' => 'siteKey1Updated',
            'secret' => true,
        ]);

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertNotEmpty($variable['body']['$id']);
        $this->assertEquals('siteKey1Updated', $variable['body']['key']);
        $this->assertEquals('', $variable['body']['value']);
        $this->assertEquals(true, $variable['body']['secret']);

        $secretVariable = $this->updateVariable($siteId, $secretVariable['body']['$id'], [
            'key' => 'siteKey3',
            'value' => 'siteValue3Updated',
        ]);

        $this->assertEquals(200, $secretVariable['headers']['status-code']);
        $this->assertNotEmpty($secretVariable['body']['$id']);
        $this->assertEquals('siteKey3', $secretVariable['body']['key']);
        $this->assertEquals('', $secretVariable['body']['value']);
        $this->assertEquals(true, $secretVariable['body']['secret']);

        $response = $this->updateVariable($siteId, $secretVariable['body']['$id'], [
            'key' => 'siteKey3',
            'secret' => false,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $secretVariable = $this->getVariable($siteId, $secretVariable['body']['$id']);

        $this->assertEquals(200, $secretVariable['headers']['status-code']);
        $this->assertNotEmpty($secretVariable['body']['$id']);
        $this->assertEquals('siteKey3', $secretVariable['body']['key']);
        $this->assertEquals('', $secretVariable['body']['value']);
        $this->assertEquals(true, $secretVariable['body']['secret']);

        $variables = $this->listVariables($siteId);

        $this->assertEquals(200, $variables['headers']['status-code']);
        $this->assertCount(3, $variables['body']['variables']);

        $response = $this->deleteVariable($siteId, $variable['body']['$id']);
        $this->assertEquals(204, $response['headers']['status-code']);
        $response = $this->deleteVariable($siteId, $variable2['body']['$id']);
        $this->assertEquals(204, $response['headers']['status-code']);
        $response = $this->deleteVariable($siteId, $secretVariable['body']['$id']);
        $this->assertEquals(204, $response['headers']['status-code']);

        $variables = $this->listVariables($siteId);

        $this->assertEquals(200, $variables['headers']['status-code']);
        $this->assertCount(0, $variables['body']['variables']);

        $this->cleanupSite($siteId);
    }

    public function testListVariablesWithLimit(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test List Variables Limit',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variable1 = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'LIMIT_KEY_1',
            'value' => 'limit-value-1',
        ]);
        $this->assertEquals(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'LIMIT_KEY_2',
            'value' => 'limit-value-2',
        ]);
        $this->assertEquals(201, $variable2['headers']['status-code']);

        // List with limit of 1
        $response = $this->listVariables($siteId, [
            'queries' => [
                Query::limit(1)->toString(),
            ],
            'total' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['variables']);
        $this->assertGreaterThanOrEqual(2, $response['body']['total']);

        $this->cleanupSite($siteId);
    }

    public function testListVariablesWithoutTotal(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test List Variables No Total',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'NO_TOTAL_KEY',
            'value' => 'no-total-value',
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);

        // List with total=false
        $response = $this->listVariables($siteId, [
            'total' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($response['body']['variables']));

        $this->cleanupSite($siteId);
    }

    public function testListVariablesCursorPagination(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test List Variables Cursor',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variable1 = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'CURSOR_KEY_1',
            'value' => 'cursor-value-1',
        ]);
        $this->assertEquals(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'CURSOR_KEY_2',
            'value' => 'cursor-value-2',
        ]);
        $this->assertEquals(201, $variable2['headers']['status-code']);

        // Get first page with limit 1
        $page1 = $this->listVariables($siteId, [
            'queries' => [
                Query::limit(1)->toString(),
            ],
            'total' => true,
        ]);

        $this->assertEquals(200, $page1['headers']['status-code']);
        $this->assertCount(1, $page1['body']['variables']);
        $cursorId = $page1['body']['variables'][0]['$id'];

        // Get next page using cursor
        $page2 = $this->listVariables($siteId, [
            'queries' => [
                Query::limit(1)->toString(),
                Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
            ],
            'total' => true,
        ]);

        $this->assertEquals(200, $page2['headers']['status-code']);
        $this->assertCount(1, $page2['body']['variables']);
        $this->assertNotEquals($cursorId, $page2['body']['variables'][0]['$id']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateVariableKey(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Update Variable Key',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'KEY_BEFORE',
            'value' => 'unchanged-value',
            'secret' => false
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update only key
        $response = $this->updateVariable($siteId, $variableId, [
            'key' => 'KEY_AFTER',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('KEY_AFTER', $response['body']['key']);
        $this->assertEquals('unchanged-value', $response['body']['value']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateVariableValueOnly(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Update Variable Value',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'UNCHANGED_KEY',
            'value' => 'value-before',
            'secret' => false
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update only value
        $response = $this->updateVariable($siteId, $variableId, [
            'value' => 'value-after',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('UNCHANGED_KEY', $response['body']['key']);
        $this->assertEquals('value-after', $response['body']['value']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateVariableNoOp(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Update Variable NoOp',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'NOOP_KEY',
            'value' => 'noop-value',
            'secret' => false
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update with no parameters should fail with 400
        $response = $this->updateVariable($siteId, $variableId, []);

        $this->assertEquals(400, $response['headers']['status-code']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateSiteBuildRuntimeMarksItNotLive(): void
    {
        $settings = [
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Build Runtime Switch',
            'outputDirectory' => './',
        ];
        $site = $this->createSite([...$settings, 'siteId' => ID::unique()]);
        $this->assertEquals(201, $site['headers']['status-code']);
        $siteId = $site['body']['$id'];

        $site = $this->updateSite([...$settings, '$id' => $siteId]);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertTrue($site['body']['live']);

        // The active build was made on the old runtime.
        $site = $this->updateSite([...$settings, 'buildRuntime' => 'static-1', '$id' => $siteId]);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertFalse($site['body']['live']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateVariableDescription(): void
    {
        $settings = [
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Update Variable Description',
            'outputDirectory' => './',
        ];

        $site = $this->createSite([...$settings, 'siteId' => ID::unique()]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $variable = $this->createVariable($siteId, [
            'variableId' => ID::unique(),
            'key' => 'STRIPE_KEY',
            'value' => 'sk_test',
            'secret' => false,
            'description' => 'Stripe key used at checkout',
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);
        $this->assertSame('Stripe key used at checkout', $variable['body']['description']);
        $variableId = $variable['body']['$id'];

        $plain = $this->createVariable($siteId, [
            'variableId' => ID::unique(),
            'key' => 'PLAIN_KEY',
            'value' => 'plain',
        ]);
        $this->assertEquals(201, $plain['headers']['status-code']);
        $this->assertSame('', $plain['body']['description']);

        // Re-saving unchanged settings marks the site live again
        $site = $this->updateSite([...$settings, '$id' => $siteId]);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertTrue($site['body']['live']);

        $response = $this->updateVariable($siteId, $variableId, [
            'description' => 'Rotated quarterly',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame('Rotated quarterly', $response['body']['description']);
        $this->assertSame('STRIPE_KEY', $response['body']['key']);
        $this->assertSame('sk_test', $response['body']['value']);
        $this->assertTrue($this->getSite($siteId)['body']['live']);

        $response = $this->updateVariable($siteId, $variableId, [
            'value' => 'sk_live',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame('Rotated quarterly', $response['body']['description']);
        $this->assertFalse($this->getSite($siteId)['body']['live']);

        $response = $this->updateVariable($siteId, $variableId, [
            'description' => '',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['description']);

        /**
         * Test for FAILURE
         */
        $variable = $this->createVariable($siteId, [
            'variableId' => ID::unique(),
            'key' => 'LONG_DESCRIPTION',
            'value' => 'value',
            'description' => \str_repeat('a', 1025),
        ]);
        $this->assertEquals(400, $variable['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $variable['body']['type']);

        $response = $this->updateVariable($siteId, $variableId, [
            'description' => \str_repeat('a', 1025),
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateVariableNotFound(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Update Variable Not Found',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $response = $this->updateVariable($siteId, 'non-existent-id', [
            'key' => 'NEW_KEY',
            'value' => 'new-value',
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('variable_not_found', $response['body']['type']);

        $this->cleanupSite($siteId);
    }

    public function testCreateVariableInvalidId(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Invalid Variable ID',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variable = $this->createVariable($siteId, [
            'variableId' => '!invalid-id!',
            'key' => 'INVALID_ID_KEY',
            'value' => 'value',
        ]);

        $this->assertEquals(400, $variable['headers']['status-code']);

        $this->cleanupSite($siteId);
    }

    public function testCreateVariableDuplicateId(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Duplicate Variable ID',
            'outputDirectory' => './',
            'siteId' => Id::unique()
        ]);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertEquals(201, $site['headers']['status-code']);

        $variableId = Id::unique();

        $variable = $this->createVariable($siteId, [
            'variableId' => $variableId,
            'key' => 'DUP_ID_KEY_1',
            'value' => 'value1',
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);

        // Attempt to create with same ID
        $duplicate = $this->createVariable($siteId, [
            'variableId' => $variableId,
            'key' => 'DUP_ID_KEY_2',
            'value' => 'value2',
        ]);

        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertEquals('variable_already_exists', $duplicate['body']['type']);

        $this->cleanupSite($siteId);
    }

    // This is first Sites test with Proxy
    // If this fails, it may not be related to variables; but Router flow failing
    public function testVariablesE2E(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Astro site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'npm ci',
            'fallbackFile' => '',
        ]);

        $this->assertNotEmpty($siteId);

        $domain = $this->setupSiteDomain($siteId);

        $secretVariable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'name',
            'value' => 'Appwrite',
        ]);

        $this->assertEquals(201, $secretVariable['headers']['status-code']);
        $this->assertNotEmpty($secretVariable['body']['$id']);
        $this->assertEquals('name', $secretVariable['body']['key']);
        $this->assertEquals('', $secretVariable['body']['value']);
        $this->assertEquals(true, $secretVariable['body']['secret']);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('astro'),
            'activate' => 'true'
        ]);

        $this->assertNotEmpty($deploymentId);

        $domain = $this->getSiteDomain($siteId);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $this->assertEventually(function () use ($proxyClient) {
            $response = $proxyClient->call(Client::METHOD_GET, '/');
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertStringContainsString('Env variable is Appwrite', (string) $response['body']);
            $this->assertStringNotContainsString('Variable not found', (string) $response['body']);
        }, 30000, 500);

        $deployment = $this->getDeployment($siteId, $deploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertGreaterThan(0, $deployment['body']['sourceSize']);
        $this->assertGreaterThan(0, $deployment['body']['buildSize']);
        $totalSize = $deployment['body']['sourceSize'] + $deployment['body']['buildSize'];
        $this->assertEquals($totalSize, $deployment['body']['totalSize']);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['deploymentId']);
        $this->assertNotEmpty($site['body']['deploymentCreatedAt']);
        $this->assertEquals($deployment['body']['$id'], $site['body']['deploymentId']);
        $this->assertEquals($deployment['body']['$createdAt'], $site['body']['deploymentCreatedAt']);

        $this->cleanupSite($siteId);
    }

    public function testScopesWithinKey(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['sites.read', 'sites.write', 'users.read']),
        ];
        $params = [
            'name' => 'Scopes within key',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
        ];

        /**
         * Test for SUCCESS
         */
        $site = $this->client->call(Client::METHOD_POST, '/sites', $headers, [
            'siteId' => Id::unique(),
            ...$params,
            'scopes' => ['users.read'],
        ]);
        $this->assertSame(201, $site['headers']['status-code']);
        $this->assertSame(['users.read'], $site['body']['scopes']);

        $siteId = $site['body']['$id'];

        $site = $this->updateSite(['$id' => $siteId, ...$params, 'scopes' => ['users.read', 'users.write']]);
        $this->assertSame(200, $site['headers']['status-code']);

        // Scopes the site already has are kept by a key that lacks them
        $site = $this->client->call(Client::METHOD_PUT, '/sites/' . $siteId, $headers, [
            ...$params,
            'scopes' => ['users.read', 'users.write'],
        ]);
        $this->assertSame(200, $site['headers']['status-code']);
        $this->assertSame(['users.read', 'users.write'], $site['body']['scopes']);

        /**
         * Test for FAILURE
         */
        $site = $this->client->call(Client::METHOD_POST, '/sites', $headers, [
            'siteId' => Id::unique(),
            ...$params,
            'scopes' => ['users.read', 'databases.write'],
        ]);
        $this->assertSame(401, $site['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_UNAUTHORIZED_SCOPE, $site['body']['type']);

        $site = $this->client->call(Client::METHOD_PUT, '/sites/' . $siteId, $headers, [
            ...$params,
            'scopes' => ['users.read', 'users.write', 'databases.write'],
        ]);
        $this->assertSame(401, $site['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_UNAUTHORIZED_SCOPE, $site['body']['type']);

        $site = $this->getSite($siteId);
        $this->assertSame(['users.read', 'users.write'], $site['body']['scopes']);

        $this->cleanupSite($siteId);
    }

    public function testScopes(): void
    {
        $site = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Astro site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'sh api-key.sh && npm ci',
            'fallbackFile' => '',
            'scopes' => ['users.read'],
        ]);

        $this->assertEquals(201, $site['headers']['status-code']);
        $this->assertEquals(['users.read'], $site['body']['scopes']);

        $siteId = $site['body']['$id'];

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals(['users.read'], $site['body']['scopes']);

        $this->setupSiteDomain($siteId);

        $secret = 'secret-' . \bin2hex(\random_bytes(8));
        $variable = $this->createVariable($siteId, [
            'variableId' => Id::unique(),
            'key' => 'SECRET_FOR_TESTS',
            'value' => $secret,
            'secret' => true,
        ]);
        $this->assertEquals(201, $variable['headers']['status-code']);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('astro'),
            'activate' => 'true'
        ]);

        // Build-time key (APPWRITE_SITE_API_KEY) can call the API with granted scopes
        $deployment = $this->getDeployment($siteId, $deploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $buildLogs = $deployment['body']['buildLogs'];
        $this->assertStringContainsStringIgnoringCase('200 OK', $buildLogs);
        $this->assertStringContainsStringIgnoringCase('"total":', $buildLogs);
        $this->assertStringContainsStringIgnoringCase('"users":', $buildLogs);

        // Neither the build key nor a secret variable printed by the build is stored in its logs
        $this->assertStringContainsString('KEY_FOR_TESTS=***', (string) $buildLogs);
        $this->assertStringNotContainsString(API_KEY_EPHEMERAL . '_ey', (string) $buildLogs);
        $this->assertStringContainsString('SECRET_FOR_TESTS=***', (string) $buildLogs);
        $this->assertStringNotContainsString($secret, (string) $buildLogs);

        $marker = 'KEY_CLAIMS_FOR_TESTS=';
        $start = \strpos((string) $buildLogs, $marker);
        $this->assertNotFalse($start, 'The build must print the key claims');
        $rest = \substr((string) $buildLogs, $start + \strlen($marker));
        $encoded = \substr($rest, 0, \strspn($rest, 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_'));
        $claims = \json_decode(\base64_decode(\strtr($encoded, '-_', '+/')), true);
        $granted = Config::getParam('computeScopes', [])['sites'] ?? [];
        $this->assertEquals($this->getProject()['$id'], $claims['projectId'] ?? null);
        $this->assertEquals(\array_values(\array_unique(\array_merge(['users.read'], $granted))), $claims['scopes'] ?? null);
        $this->assertSame($siteId, $claims['siteId'] ?? null);
        $this->assertArrayNotHasKey('functionId', $claims);

        // Runtime key (x-appwrite-key header) can call the API with granted scopes
        $domain = $this->getSiteDomain($siteId);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/api-key');
        $this->assertEquals(200, $response['headers']['status-code']);

        $body = $response['body'];
        $this->assertIsArray($body);
        $this->assertArrayHasKey('total', $body['users']);
        $this->assertArrayHasKey('users', $body['users']);
        $this->assertEphemeralKey($body['apiKey'], ['users.read'], $siteId);

        $site = $this->updateSite([
            '$id' => $siteId,
            'name' => 'Astro site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'sh api-key.sh && npm ci',
            'fallbackFile' => '',
            'scopes' => ['users.read', 'teams.read'],
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals(['users.read', 'teams.read'], $site['body']['scopes']);

        // Update omitting scopes preserves them
        $site = $this->updateSite([
            '$id' => $siteId,
            'name' => 'Astro site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'sh api-key.sh && npm ci',
            'fallbackFile' => '',
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals(['users.read', 'teams.read'], $site['body']['scopes']);

        // Update with empty scopes clears them
        $site = $this->updateSite([
            '$id' => $siteId,
            'name' => 'Astro site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'sh api-key.sh && npm ci',
            'fallbackFile' => '',
            'scopes' => [],
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals([], $site['body']['scopes']);

        $this->cleanupSite($siteId);
    }

    /**
     * @param array<string> $scopes
     */
    private function assertEphemeralKey(string $key, array $scopes, string $siteId): void
    {
        $prefix = API_KEY_EPHEMERAL . '_';
        $this->assertStringStartsWith($prefix, $key);

        $jwt = new JWT(SigningKey::current(), 'HS256', 900, 0);
        $payload = $jwt->decode(\substr($key, \strlen($prefix)));

        // Editions force extra grants onto every site key through computeScopes
        // (empty here, cloud adds proxy.invalidations.write), so a key must carry
        // the user-granted scopes plus those grants and nothing else.
        $granted = Config::getParam('computeScopes', [])['sites'] ?? [];

        $this->assertEquals($this->getProject()['$id'], $payload['projectId']);
        $this->assertEquals(\array_values(\array_unique(\array_merge($scopes, $granted))), $payload['scopes']);
        $this->assertSame($siteId, $payload['siteId'] ?? null);
        $this->assertArrayNotHasKey('functionId', $payload);
    }

    public function testListSites(): void
    {
        $buildSpecifications = $this->listSpecifications(['type' => 'builds']);

        /**
         * Test for SUCCESS
         */
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'buildSpecification' => $this->getEnabledSpecification($buildSpecifications['body']['specifications']),
            'fallbackFile' => '',
            'framework' => 'analog',
            'name' => 'Test List Sites',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $sites = $this->listSites([
            'search' => 'Test List Sites',
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(1, $sites['body']['sites']);
        $this->assertEquals('Test List Sites', $sites['body']['sites'][0]['name']);

        // Test pagination limit
        $sites = $this->listSites([
            'queries' => [
                Query::limit(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(1, $sites['body']['sites']);

        // Test pagination offset with search filter (to only count our test site)
        $sites = $this->listSites([
            'search' => 'Test List Sites',
            'queries' => [
                Query::offset(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(0, $sites['body']['sites']);

        // Test filter enabled (with search to isolate our test site)
        $sites = $this->listSites([
            'search' => 'Test List Sites',
            'queries' => [
                Query::equal('enabled', [true])->toString(),
            ],
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(1, $sites['body']['sites']);

        // Test filter disabled (with search to isolate our test site)
        $sites = $this->listSites([
            'search' => 'Test List Sites',
            'queries' => [
                Query::equal('enabled', [false])->toString(),
            ],
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(0, $sites['body']['sites']);

        // Test search name
        $sites = $this->listSites([
            'search' => 'Test List Sites'
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(1, $sites['body']['sites']);
        $this->assertEquals($sites['body']['sites'][0]['$id'], $siteId);

        // Test search framework ('analog' used because PostgreSQL treats 'other' as a fulltext stop word)
        $sites = $this->listSites([
            'search' => 'analog'
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(1, $sites['body']['sites']);
        $this->assertEquals($sites['body']['sites'][0]['$id'], $siteId);

        // Test search description
        $keyword = ID::unique();
        $describedId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Described',
            'description' => 'Renders avatars tagged ' . $keyword,
            'outputDirectory' => './',
            'siteId' => ID::unique()
        ]);

        $sites = $this->listSites([
            'search' => $keyword
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertCount(1, $sites['body']['sites']);
        $this->assertSame($describedId, $sites['body']['sites'][0]['$id']);

        $this->cleanupSite($describedId);

        /**
         * Test pagination
         */
        $siteId2 = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test List Sites 2',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $sites = $this->listSites([
            'search' => 'Test List Sites',
        ]);

        $this->assertEquals(200, $sites['headers']['status-code']);
        $this->assertEquals(2, $sites['body']['total']);
        $this->assertIsArray($sites['body']['sites']);
        $this->assertCount(2, $sites['body']['sites']);
        $this->assertEquals('Test List Sites', $sites['body']['sites'][0]['name']);
        $this->assertEquals('Test List Sites 2', $sites['body']['sites'][1]['name']);

        $sites1 = $this->listSites([
            'search' => 'Test List Sites',
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $sites['body']['sites'][0]['$id']]))->toString(),
            ],
        ]);

        $this->assertEquals(200, $sites1['headers']['status-code']);
        $this->assertCount(1, $sites1['body']['sites']);
        $this->assertEquals('Test List Sites 2', $sites1['body']['sites'][0]['name']);

        $sites2 = $this->listSites([
            'search' => 'Test List Sites',
            'queries' => [
                Query::cursorBefore(new Document(['$id' => $sites['body']['sites'][1]['$id']]))->toString(),
            ],
        ]);

        $this->assertEquals(200, $sites2['headers']['status-code']);
        $this->assertCount(1, $sites2['body']['sites']);
        $this->assertEquals('Test List Sites', $sites2['body']['sites'][0]['name']);

        /**
         * Test for FAILURE
         */
        $sites = $this->listSites([
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);
        $this->assertEquals(400, $sites['headers']['status-code']);

        $this->cleanupSite($siteId);
        $this->cleanupSite($siteId2);
    }

    public function testGetSite(): void
    {
        $buildSpecifications = $this->listSpecifications(['type' => 'builds']);

        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'buildSpecification' => $this->getEnabledSpecification($buildSpecifications['body']['specifications']),
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        /**
         * Test for SUCCESS
         */
        $site = $this->getSite($siteId);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals('Test Site', $site['body']['name']);
        $this->assertSame('', $site['body']['description']);

        /**
         * Test for FAILURE
         */
        $site = $this->getSite('x');

        $this->assertEquals(404, $site['headers']['status-code']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateSite(): void
    {
        $site = $this->createSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'description' => 'Site created via E2E test',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $siteId = $site['body']['$id'] ?? '';

        $this->assertEquals(201, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);
        $this->assertEquals('Test Site', $site['body']['name']);

        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site Updated',
            'description' => 'Updated site description',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            '$id' => $siteId,
            'installCommand' => 'npm ci'
        ]);

        $dateValidator = new DatetimeValidator();

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);
        $this->assertEquals('Test Site Updated', $site['body']['name']);
        $this->assertSame('Updated site description', $site['body']['description']);
        $this->assertEquals(true, $dateValidator->isValid($site['body']['$createdAt']));
        $this->assertEquals(true, $dateValidator->isValid($site['body']['$updatedAt']));
        $this->assertEquals('npm ci', $site['body']['installCommand']);

        // Omitting description keeps the stored one
        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Test Site Updated',
            'outputDirectory' => './',
            '$id' => $siteId,
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertSame('Updated site description', $site['body']['description']);

        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Test Site Updated',
            'description' => '',
            'outputDirectory' => './',
            '$id' => $siteId,
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertSame('', $site['body']['description']);

        /**
         * Test for FAILURE
         */
        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Test Site Updated',
            'description' => \str_repeat('a', 1025),
            'outputDirectory' => './',
            '$id' => $siteId,
        ]);

        $this->assertEquals(400, $site['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $site['body']['type']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateSitePreservesOmittedSettings(): void
    {
        $site = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Site Settings Test',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'enabled' => false,
            'logging' => false,
            'timeout' => 20,
            'installCommand' => 'npm install',
            'buildCommand' => 'npm run build',
            'startCommand' => 'npm start',
            'outputDirectory' => './dist',
            'adapter' => 'static',
            'fallbackFile' => '404.html',
            'deploymentRetention' => 14,
        ]);

        $this->assertEquals(201, $site['headers']['status-code']);
        $siteId = $site['body']['$id'] ?? '';
        $this->assertFalse($site['body']['enabled']);
        $this->assertFalse($site['body']['logging']);
        $this->assertEquals(20, $site['body']['timeout']);
        $this->assertEquals('npm install', $site['body']['installCommand']);
        $this->assertEquals('npm run build', $site['body']['buildCommand']);
        $this->assertEquals('npm start', $site['body']['startCommand']);
        $this->assertEquals('./dist', $site['body']['outputDirectory']);
        $this->assertEquals('static', $site['body']['adapter']);
        $this->assertEquals('404.html', $site['body']['fallbackFile']);
        $this->assertEquals(14, $site['body']['deploymentRetention']);

        // Perform a partial PUT update omitting those fields
        $updated = $this->updateSite([
            '$id' => $siteId,
            'name' => 'Site Settings Updated',
            'framework' => 'other',
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals('Site Settings Updated', $updated['body']['name']);
        $this->assertFalse($updated['body']['enabled']);
        $this->assertFalse($updated['body']['logging']);
        $this->assertEquals(20, $updated['body']['timeout']);
        $this->assertEquals('npm install', $updated['body']['installCommand']);
        $this->assertEquals('npm run build', $updated['body']['buildCommand']);
        $this->assertEquals('npm start', $updated['body']['startCommand']);
        $this->assertEquals('./dist', $updated['body']['outputDirectory']);
        $this->assertEquals('static', $updated['body']['adapter']);
        $this->assertEquals('404.html', $updated['body']['fallbackFile']);
        $this->assertEquals(14, $updated['body']['deploymentRetention']);

        // Assert values are preserved in the database
        $fetched = $this->getSite($siteId);
        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertEquals('Site Settings Updated', $fetched['body']['name']);
        $this->assertFalse($fetched['body']['enabled']);
        $this->assertFalse($fetched['body']['logging']);
        $this->assertEquals(20, $fetched['body']['timeout']);
        $this->assertEquals('npm install', $fetched['body']['installCommand']);
        $this->assertEquals('npm run build', $fetched['body']['buildCommand']);
        $this->assertEquals('npm start', $fetched['body']['startCommand']);
        $this->assertEquals('./dist', $fetched['body']['outputDirectory']);
        $this->assertEquals('static', $fetched['body']['adapter']);
        $this->assertEquals('404.html', $fetched['body']['fallbackFile']);
        $this->assertEquals(14, $fetched['body']['deploymentRetention']);

        $this->cleanupSite($siteId);
    }

    // public function testCreateDeploymentFromCLI() {
    //     // TODO: Implement testCreateDeploymentFromCLI() later
    // }

    public function testCreateDeploymentWithSingleContentRangeChunk(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site Single Chunk Range',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $code = $this->packageSite('static-single-file');
        $size = \filesize($code->getFilename());

        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes 0-' . ($size - 1) . '/' . $size,
        ], $this->getHeaders()), [
            'code' => $code,
            'activate' => true,
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);

        $deploymentId = $deployment['body']['$id'];

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);

            $this->assertEquals(200, $deployment['headers']['status-code']);
            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        $this->cleanupSite($siteId);
    }

    public function testCreateDeploymentOutOfOrder(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site Out of Order Upload',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        // Create a temporary large site package for chunked upload
        $tempDir = sys_get_temp_dir() . '/appwrite-test-site-' . uniqid();
        mkdir($tempDir, 0777, true);
        file_put_contents($tempDir . '/index.html', '<html><body>Hello World</body></html>');
        // Add a large dummy file to make the package span multiple chunks
        file_put_contents($tempDir . '/large.bin', random_bytes(12 * 1024 * 1024)); // 12MB non-compressible

        $codePath = $tempDir . '/code.tar.gz';
        $tar = (new Command('tar'))
            ->option('--exclude', 'code.tar.gz')
            ->flag('-czf')
            ->argument($codePath)
            ->option('-C', $tempDir)
            ->argument('.');
        Console::execute($tar, '', $this->stdout, $this->stderr);

        $totalSize = filesize($codePath);
        $chunkSize = 5 * 1024 * 1024; // 5MB chunks
        $mimeType = 'application/x-gzip';
        $chunksTotal = (int) ceil($totalSize / $chunkSize);

        $this->assertGreaterThanOrEqual(2, $chunksTotal, 'Test file must span at least 2 chunks');

        // Read all chunks into memory
        $handle = fopen($codePath, "rb");
        $this->assertNotFalse($handle, "Could not open test resource: $codePath");
        $chunks = [];
        for ($i = 0; $i < $chunksTotal; $i++) {
            $start = $i * $chunkSize;
            $end = min($start + $chunkSize, $totalSize);
            $length = $end - $start;
            $data = fread($handle, $length);
            $chunks[] = [
                'data' => $data,
                'start' => $start,
                'end' => $end - 1,
                'index' => $i,
            ];
        }
        fclose($handle);

        // Upload chunks in out-of-order sequence: last chunk first, then first, then second
        $uploadOrder = [count($chunks) - 1, 0, 1];
        $deploymentId = '';
        $deployment = null;

        foreach ($uploadOrder as $chunkIndex) {
            $chunk = $chunks[$chunkIndex];
            $curlFile = new \CURLFile(
                'data://' . $mimeType . ';base64,' . base64_encode($chunk['data']),
                $mimeType,
                'code.tar.gz'
            );

            $headers = [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => 'bytes ' . $chunk['start'] . '-' . $chunk['end'] . '/' . $totalSize,
            ];

            if (!empty($deploymentId)) {
                $headers['x-appwrite-id'] = $deploymentId;
            }

            $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', array_merge($headers, $this->getHeaders()), [
                'code' => $curlFile,
                'activate' => true,
            ]);

            $this->assertEquals(202, $deployment['headers']['status-code']);
            $deploymentId = $deployment['body']['$id'];
        }

        // Upload remaining chunks in any order to complete the file
        $remainingChunks = [];
        for ($i = 2; $i < count($chunks) - 1; $i++) {
            $remainingChunks[] = $i;
        }
        shuffle($remainingChunks);

        foreach ($remainingChunks as $chunkIndex) {
            $chunk = $chunks[$chunkIndex];
            $curlFile = new \CURLFile(
                'data://' . $mimeType . ';base64,' . base64_encode($chunk['data']),
                $mimeType,
                'code.tar.gz'
            );

            $headers = [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => 'bytes ' . $chunk['start'] . '-' . $chunk['end'] . '/' . $totalSize,
                'x-appwrite-id' => $deploymentId,
            ];

            $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', array_merge($headers, $this->getHeaders()), [
                'code' => $curlFile,
                'activate' => true,
            ]);

            $this->assertEquals(202, $deployment['headers']['status-code']);
        }



        // Wait for build to complete
        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals(200, $deployment['headers']['status-code']);
            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        // Clean up temp files
        unlink($codePath);
        unlink($tempDir . '/index.html');
        unlink($tempDir . '/large.bin');
        rmdir($tempDir);

        $this->cleanupSite($siteId);
    }

    public function testCreateDeploymentParallelChunksLargeFile(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site Parallel Chunk Deployment',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deploymentId = Id::unique();
        $tmpDirectory = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'appwrite-parallel-site-deployment-' . $deploymentId;

        mkdir($tmpDirectory);

        try {
            file_put_contents($tmpDirectory . DIRECTORY_SEPARATOR . 'index.html', '<html><body>Hello World</body></html>');
            file_put_contents($tmpDirectory . DIRECTORY_SEPARATOR . 'large.bin', random_bytes(20 * 1024 * 1024));

            $source = $tmpDirectory . DIRECTORY_SEPARATOR . 'code.tar.gz';
            $tar = (new Command('tar'))
                ->option('--exclude', 'code.tar.gz')
                ->flag('-czf')
                ->argument($source)
                ->option('-C', $tmpDirectory)
                ->argument('.');
            Console::execute($tar, '', $this->stdout, $this->stderr);

            $totalSize = filesize($source);
            $chunkSize = 5 * 1024 * 1024;
            $chunksTotal = (int) ceil($totalSize / $chunkSize);

            $this->assertGreaterThanOrEqual(4, $chunksTotal, 'Test deployment must span at least 4 chunks');

            $requests = [];
            $sourceHandle = fopen($source, 'rb');
            $this->assertNotFalse($sourceHandle, 'Could not open deployment package');

            try {
                for ($i = 0; $i < $chunksTotal; $i++) {
                    $start = $i * $chunkSize;
                    $end = min($start + $chunkSize, $totalSize) - 1;
                    $length = $end - $start + 1;
                    $chunkPath = $tmpDirectory . DIRECTORY_SEPARATOR . 'chunk-' . $i . '.part';

                    fseek($sourceHandle, $start);
                    file_put_contents($chunkPath, fread($sourceHandle, $length));

                    $requests[] = [
                        'headers' => [
                            'x-appwrite-project' => $this->getProject()['$id'],
                            'x-appwrite-key' => $this->getProject()['apiKey'],
                            'x-appwrite-id' => $deploymentId,
                            'content-range' => 'bytes ' . $start . '-' . $end . '/' . $totalSize,
                        ],
                        'chunkPath' => $chunkPath,
                    ];
                }
            } finally {
                fclose($sourceHandle);
            }

            $responses = [];
            $endpoint = parse_url($this->client->getEndpoint());
            $scheme = $endpoint['scheme'] ?? 'http';
            $host = $endpoint['host'] ?? 'appwrite';
            $port = $endpoint['port'] ?? ($scheme === 'https' ? 443 : 80);
            $basePath = rtrim($endpoint['path'] ?? '', '/');

            \Swoole\Coroutine\run(function () use ($basePath, $host, $port, $requests, $scheme, $siteId, &$responses): void {
                $wg = new \Swoole\Coroutine\WaitGroup();

                foreach ($requests as $index => $request) {
                    $wg->add();
                    \Swoole\Coroutine::create(function () use ($basePath, $host, $index, $port, $request, &$responses, $scheme, $siteId, $wg): void {
                        try {
                            for ($attempt = 0; $attempt < 3; $attempt++) {
                                $client = new \Swoole\Coroutine\Http\Client($host, (int) $port, $scheme === 'https');
                                $client->set([
                                    'timeout' => 300,
                                    'ssl_verify_peer' => false,
                                    'ssl_verify_host' => false,
                                ]);
                                $client->setHeaders($request['headers']);
                                $client->setMethod(Client::METHOD_POST);
                                $client->setData([
                                    'activate' => true,
                                ]);
                                $client->addFile($request['chunkPath'], 'code', 'application/x-gzip', 'code.tar.gz');
                                $client->execute($basePath . '/sites/' . $siteId . '/deployments');

                                $responses[$index] = [
                                    'body' => $client->body,
                                    'error' => $client->errMsg,
                                    'headers' => $client->headers ?? [],
                                    'statusCode' => $client->statusCode,
                                ];

                                $client->close();

                                if ($responses[$index]['statusCode'] !== 429) {
                                    break;
                                }

                                $retryAfter = (float) ($responses[$index]['headers']['retry-after'] ?? 0.1);
                                \Swoole\Coroutine::sleep(max($retryAfter, 0.1));
                            }
                        } finally {
                            $wg->done();
                        }
                    });
                }

                $wg->wait();
            });

            ksort($responses);

            foreach ($responses as $response) {
                $this->assertSame('', $response['error']);
                $this->assertContains($response['statusCode'], [202], (string) $response['body']);
            }

            $this->assertEventually(function () use ($siteId, $deploymentId) {
                $deployment = $this->getDeployment($siteId, $deploymentId);

                $this->assertEquals(200, $deployment['headers']['status-code']);
                $this->assertEquals('ready', $deployment['body']['status']);
                $this->assertEquals($deploymentId, $deployment['body']['$id']);
            }, 120000, 500);
        } finally {
            $this->cleanupSite($siteId);

            if (is_dir($tmpDirectory)) {
                foreach (glob($tmpDirectory . DIRECTORY_SEPARATOR . '*') ?: [] as $file) {
                    unlink($file);
                }
                rmdir($tmpDirectory);
            }
        }
    }

    public function testCreateDeployment()
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'siteId' => $siteId,
            'code' => $this->packageSite('static-single-file'),
            'activate' => true,
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);
        $this->assertEquals('waiting', $deployment['body']['status']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($deployment['body']['$createdAt']));

        $deploymentIdActive = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($siteId, $deploymentIdActive) {
            $deployment = $this->getDeployment($siteId, $deploymentIdActive);

            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        // Adapter detection pinned the site on its first successful build.
        $site = $this->getSite($siteId);
        $this->assertEquals('static', $site['body']['adapter']);
        $this->assertEquals('main.html', $site['body']['fallbackFile']);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);

        $deploymentIdInactive = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($siteId, $deploymentIdInactive) {
            $deployment = $this->getDeployment($siteId, $deploymentIdInactive);

            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        $site = $this->getSite($siteId);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentIdActive, $site['body']['deploymentId']);
        $this->assertNotEquals($deploymentIdInactive, $site['body']['deploymentId']);

        $this->cleanupDeployment($siteId, $deploymentIdActive);
        $this->cleanupDeployment($siteId, $deploymentIdInactive);
        $this->cleanupSite($siteId);
    }

    #[Retry(count: 3)]
    public function testSiteStreaming(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Streaming site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'npm ci',
            'fallbackFile' => '',
        ]);

        $this->setupDeployment($siteId, [
            'code' => $this->packageSite('astro'),
            'activate' => 'true',
        ]);

        $domain = $this->setupSiteDomain($siteId);

        // Note when each piece of the page reaches the visitor.
        $measure = function (string $path) use ($domain): array {
            $body = '';
            $arrivals = [];
            $request = \curl_init('http://' . $domain . $path);
            \curl_setopt_array($request, [
                CURLOPT_HTTPHEADER => ['Accept-Encoding: identity'],
                CURLOPT_TIMEOUT => 60,
                CURLOPT_WRITEFUNCTION => function ($handle, string $chunk) use (&$body, &$arrivals): int {
                    $body .= $chunk;
                    foreach (['first', 'second', 'third'] as $text) {
                        if (!isset($arrivals[$text]) && \str_contains($body, $text)) {
                            $arrivals[$text] = \microtime(true);
                        }
                    }
                    return \strlen($chunk);
                },
            ]);
            \curl_exec($request);

            return [\curl_getinfo($request, CURLINFO_RESPONSE_CODE), $arrivals];
        };

        // The page renders over 4s; buffered, every piece would arrive together at the end.
        [$status, $arrivals] = $measure('/stream');
        $this->assertSame(200, $status);
        $this->assertCount(3, $arrivals);
        $this->assertGreaterThan(1.5, $arrivals['second'] - $arrivals['first']);
        $this->assertGreaterThan(1.5, $arrivals['third'] - $arrivals['second']);

        // An error status stays buffered, so the proxy can still replace it with an error page.
        [$status, $arrivals] = $measure('/stream?code=500');
        $this->assertSame(500, $status);
        $this->assertCount(3, $arrivals);
        $this->assertLessThan(0.5, $arrivals['third'] - $arrivals['first']);

        $this->cleanupSite($siteId);
    }

    #[Retry(count: 3)]
    public function testAdapterDetectionSSR(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'SSR detection site',
            'framework' => 'astro',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'npm ci',
            'fallbackFile' => '',
        ]);

        $this->setupDeployment($siteId, [
            'code' => $this->packageSite('astro'),
            'activate' => 'true',
        ]);

        $site = $this->getSite($siteId);
        $this->assertEquals('ssr', $site['body']['adapter']);
        $this->assertEmpty($site['body']['fallbackFile']);

        // A second build of the same site reuses the package-manager cache.
        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('astro'),
            'activate' => 'false',
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code']);
        $deploymentId = $deployment['body']['$id'];
        $this->waitDeploymentReady($siteId, $deploymentId);

        $deployment = $this->getDeployment($siteId, $deploymentId);
        $this->assertStringContainsString('Build cache hit.', (string) $deployment['body']['buildLogs']);

        $this->cleanupSite($siteId);
    }

    public function testAdapterMismatchFailsBuild(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Adapter mismatch site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'npm ci',
            'fallbackFile' => '',
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('astro-static'),
            'activate' => 'true',
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code']);
        $deploymentId = $deployment['body']['$id'];

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);

            $this->assertEquals('failed', $deployment['body']['status']);
        }, 120000, 500);

        $deployment = $this->getDeployment($siteId, $deploymentId);
        $this->assertStringContainsString('Adapter mismatch', (string) $deployment['body']['buildLogs']);

        $this->cleanupSite($siteId);
    }

    public function testCancelDeploymentBuild(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($deployment['body']['$createdAt']));

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);

            $this->assertEquals(200, $deployment['headers']['status-code']);
            $this->assertEquals('building', $deployment['body']['status']);
        }, 100000, 250);

        $deployment = $this->cancelDeployment($siteId, $deploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertEquals('canceled', $deployment['body']['status']);

        // Ensures worker got eventually aware of cancellation and reacted properly
        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals(200, $deployment['headers']['status-code']);
            $this->assertStringContainsString('Build has been canceled.', (string) $deployment['body']['buildLogs']);
        });

        $deployment = $this->getDeployment($siteId, $deploymentId);

        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertEquals('canceled', $deployment['body']['status']);

        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testCancelDeploymentRequiresOwnership(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Owner Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        $otherSiteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Other Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        /**
         * Test for FAILURE — canceling through a site that does not own
         * the deployment must not succeed.
         */
        $response = $this->cancelDeployment($otherSiteId, $deploymentId);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('deployment_not_found', $response['body']['type']);

        $this->cleanupSite($otherSiteId);
        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testUpdateDeployment(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);

            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        /**
         * Test for SUCCESS
         */
        $dateValidator = new DatetimeValidator();

        $response = $this->updateSiteDeployment($siteId, $deploymentId);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals(true, $dateValidator->isValid($response['body']['$createdAt']));
        $this->assertEquals(true, $dateValidator->isValid($response['body']['$updatedAt']));
        $this->assertEquals($deploymentId, $response['body']['deploymentId']);

        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testUpdateSiteDeploymentRequiresOwnership(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Owner Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'true'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        $otherSiteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Other Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        /**
         * Test for FAILURE — activating through a site that does not own
         * the deployment must not succeed.
         */
        $response = $this->updateSiteDeployment($otherSiteId, $deploymentId);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('deployment_not_found', $response['body']['type']);

        // Owning site is unchanged.
        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentId, $site['body']['deploymentId']);

        /**
         * Test for SUCCESS — the owning site can still activate it.
         */
        $response = $this->updateSiteDeployment($siteId, $deploymentId);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($deploymentId, $response['body']['deploymentId']);

        $this->cleanupSite($otherSiteId);
        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testDeploymentEndpointsRequireMatchingResourceType(): void
    {
        $sharedId = Id::unique();

        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Resource type site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => $sharedId,
        ]);

        $function = $this->client->call(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'functionId' => $sharedId,
            'name' => 'Resource type function',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'execute' => ['any'],
        ]);
        $this->assertEquals(201, $function['headers']['status-code']);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false',
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code']);
        $deploymentId = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        /**
         * Test for FAILURE — a function that shares the site custom ID must not
         * read or mutate the site deployment (resourceType mismatch).
         */
        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $sharedId . '/deployments/' . $deploymentId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('deployment_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/functions/' . $sharedId . '/deployment', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'deploymentId' => $deploymentId,
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('deployment_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/functions/' . $sharedId . '/deployments/' . $deploymentId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('deployment_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS — the owning site path still works.
         */
        $response = $this->getDeployment($siteId, $deploymentId);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($deploymentId, $response['body']['$id']);

        $this->client->call(Client::METHOD_DELETE, '/functions/' . $sharedId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testCreateDuplicateDeploymentRequiresOwnership(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Owner Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        $otherSiteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Other Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        /**
         * Test for FAILURE — duplicating through a site that does not own
         * the deployment must not succeed.
         */
        $response = $this->createDuplicateDeployment($otherSiteId, $deploymentId);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('deployment_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS — the owning site can still duplicate it.
         */
        $response = $this->createDuplicateDeployment($siteId, $deploymentId);

        $this->assertEquals(202, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        $this->cleanupSite($otherSiteId);
        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testCreateDeploymentResumeRequiresOwnership(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Owner Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        $otherSiteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Other Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        /**
         * Test for FAILURE — resuming via content-range + x-appwrite-id under a
         * site that does not own the deployment must not succeed.
         * x-appwrite-id is only honored when content-range is present.
         */
        $code = $this->packageSite('static-single-file');
        $size = \filesize($code->getFilename());

        $response = $this->client->call(Client::METHOD_POST, '/sites/' . $otherSiteId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes 0-' . ($size - 1) . '/' . $size,
            'x-appwrite-id' => $deploymentId,
        ], $this->getHeaders()), [
            'code' => $code,
            'activate' => 'false',
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('deployment_not_found', $response['body']['type']);

        $this->cleanupSite($otherSiteId);
        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testCreateDeploymentRejectsShortChunk(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Short Chunk Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $upload = function (string $range, string $body, ?string $resumeId = null) use ($siteId): array {
            $headers = [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => $range,
            ];

            if ($resumeId !== null) {
                $headers['x-appwrite-id'] = $resumeId;
            }

            return $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', array_merge($headers, $this->getHeaders()), [
                'code' => new \CURLFile('data://application/x-gzip;base64,' . base64_encode($body), 'application/x-gzip', 'code.tar.gz'),
                'activate' => 'false',
            ]);
        };

        $chunkSize = 5 * 1024 * 1024;
        $totalSize = $chunkSize + 1024;

        $first = $upload('bytes 0-' . ($chunkSize - 1) . '/' . $totalSize, str_repeat('a', $chunkSize));
        $this->assertEquals(202, $first['headers']['status-code']);
        $deploymentId = $first['body']['$id'];

        /**
         * Test for FAILURE
         * The last chunk carries fewer bytes than its range announces.
         */
        $last = $upload('bytes ' . $chunkSize . '-' . ($totalSize - 1) . '/' . $totalSize, str_repeat('b', 10), $deploymentId);
        $this->assertEquals(400, $last['headers']['status-code']);
        $this->assertEquals('storage_invalid_content_range', $last['body']['type']);

        $deployment = $this->getDeployment($siteId, $deploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertEquals('failed', $deployment['body']['status']);

        // A retried chunk returns the failed deployment instead of writing to the removed source.
        $retry = $upload('bytes ' . $chunkSize . '-' . ($totalSize - 1) . '/' . $totalSize, str_repeat('b', 1024), $deploymentId);
        $this->assertEquals(202, $retry['headers']['status-code']);
        $this->assertEquals('failed', $retry['body']['status']);

        $this->cleanupSite($siteId);
    }

    public function testListDeployments(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentIdActive = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);

        $deploymentIdInactive = $deployment['body']['$id'] ?? '';

        $deployments = $this->listDeployments($siteId);

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(2, $deployments['body']['total']);
        $this->assertIsArray($deployments['body']['deployments']);
        $this->assertCount(2, $deployments['body']['deployments']);
        $this->assertArrayHasKey('sourceSize', $deployments['body']['deployments'][0]);
        $this->assertArrayHasKey('buildSize', $deployments['body']['deployments'][0]);

        /**
         * Test for FAILURE
         */
        $deployments = $this->listDeployments($siteId, [
            'search' => 'deployment',
        ]);

        $this->assertEquals(400, $deployments['headers']['status-code']);
        $this->assertSame('general_query_invalid', $deployments['body']['type']);

        $deployments = $this->listDeployments($siteId, [
            'queries' => [
                Query::limit(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertCount(1, $deployments['body']['deployments']);

        $deployments = $this->listDeployments($siteId, [
            'queries' => [
                Query::select(['status'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertArrayHasKey('status', $deployments['body']['deployments'][0]);
        $this->assertArrayHasKey('status', $deployments['body']['deployments'][1]);
        $this->assertArrayNotHasKey('sourceSize', $deployments['body']['deployments'][0]);
        $this->assertArrayNotHasKey('sourceSize', $deployments['body']['deployments'][1]);

        // Extra select query check, for attribute not allowed by filter queries
        $deployments = $this->listDeployments($siteId, [
            'queries' => [
                Query::select(['buildLogs'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertArrayHasKey('buildLogs', $deployments['body']['deployments'][0]);
        $this->assertArrayHasKey('buildLogs', $deployments['body']['deployments'][1]);
        $this->assertArrayNotHasKey('sourceSize', $deployments['body']['deployments'][0]);
        $this->assertArrayNotHasKey('sourceSize', $deployments['body']['deployments'][1]);

        $deployments = $this->listDeployments($siteId, [
            'queries' => [
                Query::offset(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertCount(1, $deployments['body']['deployments']);

        $deployments = $this->listDeployments(
            $siteId,
            [
                'queries' => [
                    Query::equal('type', ['manual'])->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(2, $deployments['body']['total']);

        $deployments = $this->listDeployments(
            $siteId,
            [
                'queries' => [
                    Query::equal('type', ['vcs'])->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(0, $deployments['body']['total']);

        $deployments = $this->listDeployments(
            $siteId,
            [
                'queries' => [
                    Query::equal('type', ['invalid-string'])->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(0, $deployments['body']['total']);

        $deployments = $this->listDeployments(
            $siteId,
            [
                'queries' => [
                    Query::greaterThan('sourceSize', 10000)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(0, $deployments['body']['total']);

        $deployments = $this->listDeployments(
            $siteId,
            [
                'queries' => [
                    Query::greaterThan('sourceSize', 0)->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(2, $deployments['body']['total']);

        $deployments = $this->listDeployments(
            $siteId,
            [
                'queries' => [
                    Query::greaterThan('sourceSize', -100)->toString(),
                ],
            ]
        );
        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(2, $deployments['body']['total']);

        /**
         * Ensure size output and size filters work exactly.
         * Prevents buildSize being counted towards deployment size
         */
        $deployments = $this->listDeployments(
            $siteId,
            [
                Query::limit(1)->toString(),
            ]
        );

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $deployments['body']['total']);
        $this->assertNotEmpty($deployments['body']['deployments'][0]['$id']);
        $this->assertNotEmpty($deployments['body']['deployments'][0]['sourceSize']);

        $deploymentId = $deployments['body']['deployments'][0]['$id'];
        $deploymentSize = $deployments['body']['deployments'][0]['sourceSize'];

        $deployments = $this->listDeployments(
            $siteId,
            [
                'queries' => [
                    Query::equal('sourceSize', [$deploymentSize])->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertGreaterThan(0, $deployments['body']['total']);

        $matchingDeployment = array_filter(
            $deployments['body']['deployments'],
            fn ($deployment) => $deployment['$id'] === $deploymentId
        );

        $this->assertNotEmpty($matchingDeployment, "Deployment with ID {$deploymentId} not found");

        $deployment = reset($matchingDeployment);
        $this->assertEquals($deploymentSize, $deployment['sourceSize']);

        $this->cleanupDeployment($siteId, $deploymentIdActive);
        $this->cleanupDeployment($siteId, $deploymentIdInactive);
        $this->cleanupSite($siteId);
    }

    public function testGetDeployment(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);

            $this->assertEquals('ready', $deployment['body']['status']);
        }, 120000, 500);

        /**
         * Test for SUCCESS
         */
        $deployment = $this->getDeployment($siteId, $deploymentId);

        $this->assertEquals(200, $deployment['headers']['status-code']);
        // A build that finishes within the measured second can report zero.
        $this->assertIsInt($deployment['body']['buildDuration']);
        $this->assertGreaterThanOrEqual(0, $deployment['body']['buildDuration']);
        $this->assertNotEmpty($deployment['body']['status']);
        $this->assertNotEmpty($deployment['body']['buildLogs']);
        $this->assertArrayHasKey('sourceSize', $deployment['body']);
        $this->assertArrayHasKey('buildSize', $deployment['body']);

        /**
         * Test for FAILURE
         */
        $deployment = $this->getDeployment($siteId, 'x');

        $this->assertEquals(404, $deployment['headers']['status-code']);

        $this->cleanupDeployment($siteId, $deploymentId);
        $this->cleanupSite($siteId);
    }

    public function testUpdateSpecs(): void
    {
        $buildSpecifications = $this->listSpecifications(['type' => 'builds']);
        $buildSpecification = $this->getEnabledSpecification($buildSpecifications['body']['specifications']);

        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'buildSpecification' => $buildSpecification,
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        /**
         * Test for SUCCESS
         */
        // Change the function specs
        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'buildSpecification' => $buildSpecification,
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            '$id' => $siteId,
            'runtimeSpecification' => Specification::S_1VCPU_1GB,
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);
        $this->assertEquals($buildSpecification, $site['body']['buildSpecification']);
        $this->assertEquals(Specification::S_1VCPU_1GB, $site['body']['runtimeSpecification']);

        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            '$id' => $siteId,
            'runtimeSpecification' => Specification::S_1VCPU_1GB,
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);
        $this->assertEquals($buildSpecification, $site['body']['buildSpecification']);
        $this->assertEquals(Specification::S_1VCPU_1GB, $site['body']['runtimeSpecification']);

        // Change the specs to 1vcpu 512mb
        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'buildSpecification' => $buildSpecification,
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            '$id' => $siteId,
            'runtimeSpecification' => Specification::S_1VCPU_512MB,
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);
        $this->assertEquals($buildSpecification, $site['body']['buildSpecification']);
        $this->assertEquals(Specification::S_1VCPU_512MB, $site['body']['runtimeSpecification']);

        /**
         * Test for FAILURE
         */

        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            '$id' => $siteId,
            'buildSpecification' => 's-2vcpu-512mb', // Invalid specification
        ]);

        $this->assertEquals(400, $site['headers']['status-code']);
        $this->assertStringStartsWith('Invalid `buildSpecification` param: Specification must be one of:', $site['body']['message']);

        $site = $this->updateSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            '$id' => $siteId,
            'runtimeSpecification' => 's-2vcpu-512mb', // Invalid specification
        ]);

        $this->assertEquals(400, $site['headers']['status-code']);
        $this->assertStringStartsWith('Invalid `runtimeSpecification` param: Specification must be one of:', $site['body']['message']);

        $this->cleanupSite($siteId);
    }

    public function testDeleteDeployment(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'false'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);

            $this->assertEquals('ready', $deployment['body']['status']);
            $buildLogs = (string) $deployment['body']['buildLogs'];
            $screenshotsCaptured = ! empty($deployment['body']['screenshotLight'])
                && ! empty($deployment['body']['screenshotDark']);
            $this->assertTrue(
                \str_contains($buildLogs, 'Screenshot capturing finished.')
                || \str_contains($buildLogs, 'Screenshot capturing failed.')
                || $screenshotsCaptured,
                'Screenshot worker did not finish: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT)
            );
        }, 120000, 500);

        /**
         * Test for SUCCESS
         */
        $deployment = $this->client->call(Client::METHOD_DELETE, '/sites/' . $siteId . '/deployments/' . $deploymentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $deployment['headers']['status-code']);
        $this->assertEmpty($deployment['body']);

        $deployment = $this->getDeployment($siteId, $deploymentId);

        $this->assertEquals(404, $deployment['headers']['status-code']);
    }

    public function testDeleteDeploymentWithMissingSource(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Delete Deployment With Missing Source',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => ID::unique()
        ]);

        $tempDir = sys_get_temp_dir() . '/appwrite-test-site-' . uniqid();
        mkdir($tempDir, 0777, true);
        file_put_contents($tempDir . '/index.html', '<html><body>Hello World</body></html>');
        file_put_contents($tempDir . '/large.bin', random_bytes(6 * 1024 * 1024));

        $codePath = $tempDir . '/code.tar.gz';
        $tar = (new Command('tar'))
            ->option('--exclude', 'code.tar.gz')
            ->flag('-czf')
            ->argument($codePath)
            ->option('-C', $tempDir)
            ->argument('.');
        Console::execute($tar, '', $this->stdout, $this->stderr);

        $totalSize = filesize($codePath);
        $chunkSize = 5 * 1024 * 1024;
        $this->assertGreaterThan($chunkSize, $totalSize, 'Test file must span at least 2 chunks');

        $handle = fopen($codePath, 'rb');
        $this->assertNotFalse($handle);
        $firstChunk = fread($handle, $chunkSize);
        fclose($handle);

        unlink($codePath);
        unlink($tempDir . '/index.html');
        unlink($tempDir . '/large.bin');
        rmdir($tempDir);

        // Only the first chunk is uploaded, so the source file is never assembled.
        $mimeType = 'application/x-gzip';
        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes 0-' . ($chunkSize - 1) . '/' . $totalSize,
        ], $this->getHeaders()), [
            'code' => new \CURLFile('data://' . $mimeType . ';base64,' . base64_encode($firstChunk), $mimeType, 'code.tar.gz'),
            'activate' => 'false',
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $deploymentId = $deployment['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $deployment = $this->client->call(Client::METHOD_DELETE, '/sites/' . $siteId . '/deployments/' . $deploymentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $deployment['headers']['status-code']);

        $this->cleanupSite($siteId);
    }

    public function testDeleteSite(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $site = $this->deleteSite($siteId);

        $this->assertEquals(204, $site['headers']['status-code']);
        $this->assertEmpty($site['body']);

        $function = $this->getSite($siteId);

        $this->assertEquals(404, $function['headers']['status-code']);
    }

    public function testDeleteSiteBuildCache(): void
    {
        $siteId = $this->setupBuildCacheSite();
        $builds = getDevice(APP_STORAGE_BUILDS . '/app-' . $this->getProject()['$id']);
        $cache = $this->buildCache($siteId, 'node-22');
        $this->assertTrue($builds->exists($cache), 'The build left no cache to clean up');

        $response = $this->deleteSite($siteId);
        $this->assertSame(204, $response['headers']['status-code']);

        $this->assertEventually(function () use ($builds, $cache): void {
            \clearstatcache();
            $this->assertFalse($builds->exists($cache), 'Deleting the site left its build cache behind');
        }, 60000, 500);
    }

    public function testUpdateSiteRuntimeBuildCache(): void
    {
        $siteId = $this->setupBuildCacheSite();
        $builds = getDevice(APP_STORAGE_BUILDS . '/app-' . $this->getProject()['$id']);
        $cache = $this->buildCache($siteId, 'node-22');
        $this->assertTrue($builds->exists($cache), 'The build left no cache to clean up');

        // Builds key a new cache for the new runtime, so nothing would read or delete the old one
        $response = $this->updateSite([
            '$id' => $siteId,
            'name' => 'Test Build Cache Site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        \clearstatcache();
        $this->assertFalse($builds->exists($cache), 'Changing the build runtime left the previous build cache behind');

        $this->cleanupSite($siteId);
    }

    private function setupBuildCacheSite(): string
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Test Build Cache Site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);
        $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static'),
            'activate' => 'true',
        ]);

        return $siteId;
    }

    /**
     * Where builds of this site on this runtime keep their package-manager cache.
     */
    private function buildCache(string $siteId, string $buildRuntime): string
    {
        return Deployments::resourceCachePath($this->getProject()['$id'], new Document([
            '$id' => $siteId,
            '$collection' => 'sites',
            'buildRuntime' => $buildRuntime,
        ]));
    }

    public function testDeleteSiteRulesCleanup(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Test Rules Cleanup Site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);

        $this->assertNotEmpty($siteId);

        // Create a manual deployment rule (type = 'deployment')
        $domain = $this->setupSiteDomain($siteId);
        $this->assertNotEmpty($domain);

        // Create a redirect rule (type = 'redirect')
        $redirectDomain = \uniqid() . '-redirect-cleanup.custom.localhost';
        $redirectRule = $this->client->call(Client::METHOD_POST, '/proxy/rules/redirect', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => $redirectDomain,
            'url' => 'https://appwrite.io',
            'statusCode' => 301,
            'resourceType' => 'site',
            'resourceId' => $siteId,
        ]);

        $this->assertEquals(201, $redirectRule['headers']['status-code']);
        $this->assertNotEmpty($redirectRule['body']['$id']);

        // Verify both rules exist (no type filter — catches all rule types)
        $rules = $this->client->call(Client::METHOD_GET, '/proxy/rules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('deploymentResourceId', [$siteId])->toString()
            ]
        ]);

        $this->assertEquals(200, $rules['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, $rules['body']['total']);

        // Delete the site
        $this->cleanupSite($siteId);

        // Verify ALL rules (deployment + redirect) are cleaned up
        $this->assertEventually(function () use ($siteId) {
            $rules = $this->client->call(Client::METHOD_GET, '/proxy/rules', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::equal('deploymentResourceId', [$siteId])->toString()
                ]
            ]);

            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
        }, 5000, 500);
    }

    public function testGetFrameworks(): void
    {
        $frameworks = $this->client->call(Client::METHOD_GET, '/sites/frameworks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(200, $frameworks['headers']['status-code']);
        $this->assertGreaterThan(0, $frameworks['body']['total']);

        $framework = $frameworks['body']['frameworks'][0];

        $this->assertArrayHasKey('name', $framework);
        $this->assertArrayHasKey('key', $framework);
        $this->assertArrayHasKey('buildRuntime', $framework);
        $this->assertArrayHasKey('runtimes', $framework);
        $this->assertArrayHasKey('adapters', $framework);
        $this->assertIsArray($framework['adapters']);
        $this->assertArrayHasKey('key', $framework['adapters'][0]);
        $this->assertArrayHasKey('installCommand', $framework['adapters'][0]);
        $this->assertArrayHasKey('buildCommand', $framework['adapters'][0]);
        $this->assertArrayHasKey('outputDirectory', $framework['adapters'][0]);

        // The test env enables static-1,node-22 only, so the node-26 default falls back to node-22.
        $nextjs = \array_values(\array_filter($frameworks['body']['frameworks'], fn (array $framework) => $framework['key'] === 'nextjs'))[0];
        $this->assertSame('node-22', $nextjs['buildRuntime']);
        $this->assertSame(['node-22'], $nextjs['runtimes']);

        $site = $this->createSite([
            'buildRuntime' => $nextjs['buildRuntime'],
            'framework' => 'nextjs',
            'adapter' => 'ssr',
            'name' => 'Framework Default Site',
            'siteId' => ID::unique(),
        ]);
        $this->assertEquals(201, $site['headers']['status-code']);
        $this->assertSame('node-22', $site['body']['buildRuntime']);

        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['queries' => [Query::limit(100)->toString()]]);
        $this->assertEquals(200, $templates['headers']['status-code']);

        $nodeDefaults = [];
        foreach ($templates['body']['templates'] as $template) {
            foreach ($template['frameworks'] as $templateFramework) {
                if (\str_starts_with($templateFramework['buildRuntime'], 'node-')) {
                    $nodeDefaults[] = $templateFramework['buildRuntime'];
                }
            }
        }
        $this->assertNotEmpty($nodeDefaults);
        $this->assertSame(['node-22'], \array_values(\array_unique($nodeDefaults)));
    }

    public function testListRuntimes(): void
    {
        $list = fn (array $queries = []): array => $this->client->call(Client::METHOD_GET, '/sites/runtimes', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['queries' => \array_map(fn (Query $query): string => $query->toString(), $queries)]);

        // The test env enables static-1 and node-22 for Sites (_APP_SITES_RUNTIMES), and schedules no stages.
        $runtimes = $list();
        $this->assertSame(200, $runtimes['headers']['status-code']);
        $this->assertEqualsCanonicalizing(['static-1', 'node-22'], \array_column($runtimes['body']['runtimes'], '$id'));
        $this->assertSame(2, $runtimes['body']['total']);
        foreach ($runtimes['body']['runtimes'] as $runtime) {
            $this->assertSame('supported', $runtime['stage']);
            $this->assertNull($runtime['frozenAt']);
            $this->assertNull($runtime['replacement']);
        }

        $runtimes = $list([Query::equal('key', ['node'])]);
        $this->assertSame(200, $runtimes['headers']['status-code']);
        $this->assertSame(['node-22'], \array_column($runtimes['body']['runtimes'], '$id'));

        $this->assertSame(0, $list([Query::equal('stage', ['deprecated'])])['body']['total']);
    }

    public function testListFrameworksWithQueries(): void
    {
        $list = fn (array $queries): array => $this->client->call(Client::METHOD_GET, '/sites/frameworks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['queries' => \array_map(fn (Query $query): string => $query->toString(), $queries)]);
        $keys = fn (array $response): array => \array_column($response['body']['frameworks'], 'key');

        // Test for SUCCESS: filtered by key, with the adapters still attached
        $frameworks = $list([Query::equal('key', ['nextjs'])]);
        $this->assertSame(200, $frameworks['headers']['status-code']);
        $this->assertSame(['nextjs'], $keys($frameworks));
        $this->assertSame(1, $frameworks['body']['total']);
        $this->assertContains('ssr', \array_column($frameworks['body']['frameworks'][0]['adapters'], 'key'));

        // Test for SUCCESS: ordered by name
        $names = \array_column($list([Query::orderAsc('name')])['body']['frameworks'], 'name');
        $this->assertGreaterThanOrEqual(2, \count($names));
        $sorted = $names;
        \sort($sorted);
        $this->assertSame($sorted, $names);

        // Test for FAILURE: adapters are not queryable
        $frameworks = $list([Query::equal('adapters', ['ssr'])]);
        $this->assertSame(400, $frameworks['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $frameworks['body']['type']);
    }

    public function testListFrameworksAndSpecificationsTotal(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        $frameworks = $this->client->call(Client::METHOD_GET, '/sites/frameworks', $headers, ['total' => true]);
        $this->assertEquals(200, $frameworks['headers']['status-code']);
        $this->assertCount($frameworks['body']['total'], $frameworks['body']['frameworks']);
        $this->assertGreaterThan(0, $frameworks['body']['total']);

        $frameworks = $this->client->call(Client::METHOD_GET, '/sites/frameworks', $headers, ['total' => false]);
        $this->assertEquals(200, $frameworks['headers']['status-code']);
        $this->assertEquals(0, $frameworks['body']['total']);
        $this->assertNotEmpty($frameworks['body']['frameworks']);

        $specifications = $this->listSpecifications(['total' => true]);
        $this->assertEquals(200, $specifications['headers']['status-code']);
        $this->assertCount($specifications['body']['total'], $specifications['body']['specifications']);
        $this->assertGreaterThan(0, $specifications['body']['total']);

        $specifications = $this->listSpecifications(['total' => false]);
        $this->assertEquals(200, $specifications['headers']['status-code']);
        $this->assertEquals(0, $specifications['body']['total']);
        $this->assertNotEmpty($specifications['body']['specifications']);
    }

    public function testGetFrameworksHidesStartCommand(): void
    {
        $frameworks = $this->client->call(Client::METHOD_GET, '/sites/frameworks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(200, $frameworks['headers']['status-code']);
        $this->assertGreaterThan(0, $frameworks['body']['total']);

        $this->assertStringNotContainsString('startCommand', (string) json_encode($frameworks['body']));
    }

    public function testCreateSiteHidesStartCommand(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'SSR site without a start command',
            'framework' => 'nextjs',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './.next',
            'buildCommand' => 'npm run build',
            'installCommand' => 'npm install',
        ]);

        $site = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $site['headers']['status-code']);

        // An omitted start command stays empty; the runtime resolves its own default at boot.
        $this->assertSame('', $site['body']['startCommand']);

        $this->cleanupSite($siteId);
    }

    public function testSiteStatic(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Non-SPA site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);

        $this->assertNotEmpty($siteId);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static-spa'),
            'activate' => 'true'
        ]);

        $this->assertNotEmpty($deploymentId);

        $domain = $this->setupSiteDomain($siteId);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString("Index page", (string) $response['body']);

        $this->assertArrayHasKey('x-appwrite-log-id', $response['headers']);
        $this->assertNotEmpty($response['headers']['x-appwrite-log-id']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString("Contact page", (string) $response['body']);

        $response = $proxyClient->call(Client::METHOD_GET, '/non-existing', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertStringContainsString("Page not found", (string) $response['body']); // Title
        $this->assertStringContainsString("Go to homepage", (string) $response['body']); // Button
        $this->assertStringNotContainsString("Powered by", (string) $response['body']); // Brand

        $this->cleanupSite($siteId);
    }

    public function testRootDirectoryMustStayInsideRepository(): void
    {
        /**
         * Test for SUCCESS
         */
        $site = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Root directory test',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'providerRootDirectory' => '/sites/starter',
        ]);

        $this->assertSame(201, $site['headers']['status-code']);
        $this->assertSame('/sites/starter', $site['body']['providerRootDirectory']);

        $siteId = $site['body']['$id'];

        /**
         * Test for FAILURE
         */
        foreach (['..', '../other', 'sites/../../storage', '/../etc'] as $rootDirectory) {
            $deployment = $this->createTemplateDeployment($siteId, [
                'repository' => 'templates-for-sites',
                'owner' => 'appwrite',
                'rootDirectory' => $rootDirectory,
                'type' => 'branch',
                'reference' => 'main',
                'activate' => true,
            ]);
            $this->assertSame(400, $deployment['headers']['status-code'], $rootDirectory);
            $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $deployment['body']['type']);

            $created = $this->createSite([
                'siteId' => Id::unique(),
                'name' => 'Root directory test',
                'framework' => 'other',
                'buildRuntime' => 'node-22',
                'providerRootDirectory' => $rootDirectory,
            ]);
            $this->assertSame(400, $created['headers']['status-code'], $rootDirectory);

            $updated = $this->updateSite([
                '$id' => $siteId,
                'name' => 'Root directory test',
                'framework' => 'other',
                'buildRuntime' => 'node-22',
                'providerRootDirectory' => $rootDirectory,
            ]);
            $this->assertSame(400, $updated['headers']['status-code'], $rootDirectory);
        }

        $site = $this->getSite($siteId);
        $this->assertSame('/sites/starter', $site['body']['providerRootDirectory']);

        $this->cleanupSite($siteId);
    }

    #[Retry(count: 3)]
    public function testSiteTemplate(): void
    {
        $template = $this->getTemplate('playground-for-astro');
        $this->assertEquals(200, $template['headers']['status-code']);

        $template = $template['body'];

        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Template site',
            'framework' => $template['frameworks'][0]['key'],
            'adapter' => $template['frameworks'][0]['adapter'],
            'buildRuntime' => $template['frameworks'][0]['buildRuntime'],
            'outputDirectory' => $template['frameworks'][0]['outputDirectory'],
            'buildCommand' => $template['frameworks'][0]['buildCommand'],
            'installCommand' => $template['frameworks'][0]['installCommand'],
            'fallbackFile' => $template['frameworks'][0]['fallbackFile'],
        ]);

        $this->assertNotEmpty($siteId);

        $deployment = $this->createTemplateDeployment($siteId, [
            'repository' => $template['providerRepositoryId'],
            'owner' => $template['providerOwner'],
            'rootDirectory' => $template['frameworks'][0]['providerRootDirectory'],
            'type' => 'tag',
            'reference' => $template['providerVersion'],
            'activate' => true
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);

        $deployment = $this->getDeployment($siteId, $deployment['body']['$id']);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertEquals(0, $deployment['body']['sourceSize']);
        $this->assertEquals(0, $deployment['body']['buildSize']);
        $this->assertEquals(0, $deployment['body']['totalSize']);

        $this->assertEventually(function () use ($siteId) {
            $site = $this->getSite($siteId);
            $this->assertNotEmpty($site['body']['deploymentId']);
        }, 120000, 500);

        $domain = $this->setupSiteDomain($siteId);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/');

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString("Astro Blog", (string) $response['body']);
        $this->assertStringContainsString("Hello, Astronaut!", (string) $response['body']);

        $response = $proxyClient->call(Client::METHOD_GET, '/about');

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString("Astro Blog", (string) $response['body']);
        $this->assertStringContainsString("About Me", (string) $response['body']);

        $deployment = $this->getDeployment($siteId, $deployment['body']['$id']);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertGreaterThan(0, $deployment['body']['sourceSize']);
        $this->assertGreaterThan(0, $deployment['body']['buildSize']);
        $totalSize = $deployment['body']['sourceSize'] + $deployment['body']['buildSize'];
        $this->assertEquals($totalSize, $deployment['body']['totalSize']);

        $this->cleanupSite($siteId);
    }





    public function testSiteDomainReclaiming(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Startup site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);

        $this->assertNotEmpty($siteId);

        $subdomain = 'startup' . \uniqid();
        $domain = $this->setupSiteDomain($siteId, $subdomain);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static'),
            'activate' => 'true'
        ]);

        $this->assertNotEmpty($deploymentId);

        $domain = $this->getSiteDomain($siteId);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/');

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringNotContainsString("This domain is not connected to any Appwrite resource yet", (string) $response['body']);

        $site2 = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Startup 2 site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);

        $siteId2 = $site2['body']['$id'];

        $sitesDomain = \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0];
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/site', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => $subdomain . '.' . $sitesDomain,
            'siteId' => $siteId2,
        ]);

        $this->assertEquals(409, $rule['headers']['status-code']);

        $this->cleanupSite($siteId);

        $this->assertEventually(function () use ($domain) {
            $rules = $this->client->call(Client::METHOD_GET, '/proxy/rules', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::equal('domain', [$domain])->toString(),
                ],
            ]);

            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
        }, 120000, 500);

        $response = $proxyClient->call(Client::METHOD_GET, '/');

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertStringContainsString("This page is empty, but you can make it yours.", (string) $response['body']);

        $site = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Startup 2 site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);

        $this->assertEquals(201, $site['headers']['status-code']);
        $this->assertNotEmpty($site['body']['$id']);

        $siteId = $site['body']['$id'];

        $domain = $this->setupSiteDomain($siteId, $subdomain);

        $this->assertNotEmpty($domain);

        $this->cleanupSite($site['body']['$id']);
    }

    public function testSitePreviewBranding(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'A site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);

        $this->assertNotEmpty($siteId);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static'),
            'activate' => 'true'
        ]);
        $this->assertNotEmpty($deploymentId);

        $siteDomain = $this->setupSiteDomain($siteId);
        $this->assertNotEmpty($siteDomain);

        $deploymentDomain = $this->getDeploymentDomain($deploymentId);
        $this->assertNotEmpty($deploymentDomain);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $siteDomain);
        $response = $proxyClient->call(Client::METHOD_GET, '/');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString("Hello Appwrite", (string) $response['body']);
        $this->assertStringNotContainsString("Preview by", (string) $response['body']);
        $contentLength = $response['headers']['content-length'];

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $deploymentDomain);
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);

        $apiKey = $this->createPreviewKey($deploymentDomain, $deploymentId);
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString("Hello Appwrite", (string) $response['body']);
        $this->assertStringContainsString("Preview by", (string) $response['body']);
        $this->assertGreaterThan($contentLength, $response['headers']['content-length']);

        $response = $proxyClient->call(Client::METHOD_GET, '/non-existing-path', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertStringContainsString("Page not found", (string) $response['body']);
        $this->assertStringNotContainsString("Preview by", (string) $response['body']);
        $this->assertGreaterThan($contentLength, $response['headers']['content-length']);

        $this->cleanupSite($siteId);
    }

    public function testSitePreviewKeyBoundToRule(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Preview key site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);
        $this->assertNotEmpty($siteId);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static'),
            'activate' => 'true'
        ]);
        $this->assertNotEmpty($deploymentId);
        $otherDeploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static'),
        ]);
        $this->assertNotEmpty($otherDeploymentId);

        $domain = $this->getDeploymentDomain($deploymentId);
        $otherDomain = $this->getDeploymentDomain($otherDeploymentId);
        $apiKey = $this->createPreviewKey($domain, $deploymentId);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        /**
         * Test for SUCCESS
         */
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Hello Appwrite', (string) $response['body']);

        /**
         * Test for FAILURE
         */
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
            'x-appwrite-hostname' => $otherDomain,
        ]);
        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);

        $proxyClient->setEndpoint('http://' . $otherDomain);
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertSame(301, $response['headers']['status-code']);

        $jwt = new JWT(System::getEnv('_APP_OPENSSL_KEY_V1'), 'HS256', 900, 0);
        $unbound = $jwt->encode([
            Key::PURPOSE_CLAIM => Key::PURPOSE,
            'projectCheckDisabled' => true,
            'previewAuthDisabled' => true,
        ]);
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-key' => API_KEY_EPHEMERAL . '_' . $unbound,
        ]);
        $this->assertSame(301, $response['headers']['status-code']);

        $this->cleanupSite($siteId);
    }

    private function createPreviewKey(string $hostname, string $deploymentId): string
    {
        $jwt = new JWT(System::getEnv('_APP_OPENSSL_KEY_V1'), 'HS256', 900, 0);

        return API_KEY_EPHEMERAL . '_' . $jwt->encode([
            Key::PURPOSE_CLAIM => Key::PURPOSE,
            'hostname' => $hostname,
            'projectId' => $this->getProject()['$id'],
            'deploymentId' => $deploymentId,
            'hostnameOverride' => true,
            'previewAuthDisabled' => true,
        ]);
    }

    public function testSiteCors(): void
    {
        // Create rule together with site
        $subdomain = 'startup' . \uniqid();

        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Startup site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
            'subdomain' => $subdomain
        ]);

        $this->assertNotEmpty($siteId);

        $this->setupSiteDomain($siteId, $subdomain);
        $domain = $this->getSiteDomain($siteId);

        $this->assertNotEmpty($domain);

        $url = 'http://' . $domain;

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'referer' => $url,
            'origin' => $url,
        ]));

        $this->assertEquals($url, $response['headers']['access-control-allow-origin']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'unknown',
            'referer' => $url,
            'origin' => $url,
        ]));

        $this->assertArrayNotHasKey('access-control-allow-origin', $response['headers']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'referer' => 'http://unknown.com',
            'origin' => 'http://unknown.com'
        ]));

        $this->assertArrayNotHasKey('access-control-allow-origin', $response['headers']);
    }

    public function testSiteDownload(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'fallbackFile' => '',
            'framework' => 'other',
            'name' => 'Test Site',
            'adapter' => 'static',
            'outputDirectory' => './',
            'providerBranch' => 'main',
            'providerRootDirectory' => './',
            'siteId' => Id::unique()
        ]);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => true
        ]);

        $this->assertNotEmpty($deploymentId);

        $response = $this->getDeploymentDownload($siteId, $deploymentId, 'source');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('application/gzip', $response['headers']['content-type']);
        $this->assertGreaterThan(0, $response['headers']['content-length']);
        $this->assertGreaterThan(0, \strlen($response['body']));

        $deploymentMd5 = \md5($response['body']);

        $response = $this->getDeploymentDownload($siteId, $deploymentId, 'output');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('application/octet-stream', $response['headers']['content-type']);
        $this->assertGreaterThan(0, $response['headers']['content-length']);
        $this->assertGreaterThan(0, \strlen($response['body']));

        $buildMd5 = \md5($response['body']);

        $this->assertNotSame($deploymentMd5, $buildMd5);

        $unscoped = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/deployments/' . $deploymentId . '/download', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['users.read']),
        ], ['type' => 'source']);
        $this->assertSame(401, $unscoped['headers']['status-code']);

        // Range bounds are inclusive and an end past the last byte is clamped to it.
        $size = \strlen($response['body']);

        $range = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/deployments/' . $deploymentId . '/download', array_merge([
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

        $rejected = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/deployments/' . $deploymentId . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . $size . '-',
        ], $this->getHeaders()), [
            'type' => 'output',
        ]);

        $this->assertEquals(416, $rejected['headers']['status-code']);

        // A plain tar keeps its format on download, whatever the extension's casing.
        $tarPath = \sys_get_temp_dir() . '/appwrite-site-' . \uniqid('', true) . '.tar';
        Console::execute((new Command('tar'))
            ->flag('-cf')
            ->argument($tarPath)
            ->option('-C', \realpath(__DIR__ . '/../../../resources/sites/static-single-file'))
            ->argument('.'), '', $this->stdout, $this->stderr);

        $deployment = $this->createDeployment($siteId, [
            'code' => new \CURLFile($tarPath, 'application/x-tar', 'code.TAR'),
            'activate' => 'false',
        ]);
        \unlink($tarPath);

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $deploymentId = $deployment['body']['$id'];
        $this->waitDeploymentReady($siteId, $deploymentId);

        $response = $this->getDeploymentDownload($siteId, $deploymentId, 'source');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('application/x-tar', $response['headers']['content-type']);
        $this->assertEquals('attachment; filename="' . $deploymentId . '-source.tar"', $response['headers']['content-disposition']);

        $this->cleanupSite($siteId);
    }



    public function testDuplicateDeployment(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Duplicate deployment Site',
            'adapter' => 'static',
            'fallbackFile' => '404.html',
            'siteId' => Id::unique()
        ]);
        $this->assertNotEmpty($siteId);

        $domain = $this->setupSiteDomain($siteId);
        $this->assertNotEmpty($domain);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $deploymentId1 = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static-spa'),
            'activate' => true
        ]);
        $this->assertNotEmpty($deploymentId1);

        $this->assertEventually(function () use ($proxyClient) {
            $response = $proxyClient->call(Client::METHOD_GET, '/not-found');
            $this->assertStringContainsString('Customized 404 page', (string) $response['body']);
        }, 30000, 500);

        $site = $this->updateSite([
            '$id' => $siteId,
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Duplicate deployment Site',
            'adapter' => 'static',
            'fallbackFile' => 'index.html',
        ]);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals('index.html', $site['body']['fallbackFile']);

        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments/duplicate', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-sdk-language' => 'cli'
        ], $this->getHeaders()), [
            'deploymentId' => $deploymentId1,
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);

        $cliDeploymentId = $deployment['body']['$id'];
        $this->assertNotEmpty($cliDeploymentId);

        $deployment = $this->getDeployment($siteId, $cliDeploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertGreaterThan(0, $deployment['body']['sourceSize']);
        $this->assertEquals(0, $deployment['body']['buildSize']);
        $this->assertEquals($deployment['body']['sourceSize'], $deployment['body']['totalSize']);
        $this->assertEquals('cli', $deployment['body']['type']);

        $this->waitDeploymentReady($siteId, $cliDeploymentId);
        $this->waitDeploymentActivated($siteId, $cliDeploymentId);

        // create another duplicate deployment with manual trigger
        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments/duplicate', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'deploymentId' => $deploymentId1,
        ]);

        $this->assertEquals(202, $deployment['headers']['status-code']);

        $manualDeploymentId = $deployment['body']['$id'];
        $this->assertNotEmpty($manualDeploymentId);

        $deployment = $this->getDeployment($siteId, $manualDeploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertGreaterThan(0, $deployment['body']['sourceSize']);
        $this->assertEquals(0, $deployment['body']['buildSize']);
        $this->assertEquals($deployment['body']['sourceSize'], $deployment['body']['totalSize']);
        $this->assertEquals('manual', $deployment['body']['type']);

        $this->waitDeploymentReady($siteId, $manualDeploymentId);
        $this->waitDeploymentActivated($siteId, $manualDeploymentId);

        $this->assertEventually(function () use ($proxyClient) {
            $response = $proxyClient->call(Client::METHOD_GET, '/not-found');
            $this->assertStringContainsString('Index page', (string) $response['body']);
        }, 30000, 500);

        $deployment = $this->getDeployment($siteId, $manualDeploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertGreaterThan(0, $deployment['body']['sourceSize']);
        $this->assertGreaterThan(0, $deployment['body']['buildSize']);
        $totalSize = $deployment['body']['sourceSize'] + $deployment['body']['buildSize'];
        $this->assertEquals($totalSize, $deployment['body']['totalSize']);

        $this->cleanupSite($siteId);
    }

    public function testUpdateDeploymentStatus(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Activate test Site',
            'siteId' => Id::unique(),
            'adapter' => 'static',
        ]);
        $this->assertNotEmpty($siteId);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertArrayHasKey('latestDeploymentId', $site['body']);
        $this->assertArrayHasKey('latestDeploymentCreatedAt', $site['body']);
        $this->assertArrayHasKey('latestDeploymentStatus', $site['body']);
        $this->assertEmpty($site['body']['latestDeploymentId']);
        $this->assertEmpty($site['body']['latestDeploymentCreatedAt']);
        $this->assertEmpty($site['body']['latestDeploymentStatus']);

        $domain = $this->setupSiteDomain($siteId);
        $this->assertNotEmpty($domain);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $deploymentId1 = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static'),
            'activate' => true
        ]);
        $this->assertNotEmpty($deploymentId1);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentId1, $site['body']['latestDeploymentId']);
        $this->assertEquals('ready', $site['body']['latestDeploymentStatus']);

        $response = $proxyClient->call(Client::METHOD_GET, '/');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Hello Appwrite', (string) $response['body']);

        $deploymentId2 = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static-spa'),
            'activate' => true
        ]);
        $this->assertNotEmpty($deploymentId2);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentId2, $site['body']['latestDeploymentId']);
        $this->assertEquals('ready', $site['body']['latestDeploymentStatus']);

        $response = $proxyClient->call(Client::METHOD_GET, '/');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Index page', (string) $response['body']);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentId2, $site['body']['deploymentId']);
        $this->assertEquals($deploymentId2, $site['body']['latestDeploymentId']);
        $this->assertEquals('ready', $site['body']['latestDeploymentStatus']);

        $site = $this->updateSiteDeployment($siteId, $deploymentId1);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentId1, $site['body']['deploymentId']);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentId1, $site['body']['deploymentId']);
        $this->assertEquals($deploymentId2, $site['body']['latestDeploymentId']);
        $this->assertEquals('ready', $site['body']['latestDeploymentStatus']);

        $response = $proxyClient->call(Client::METHOD_GET, '/');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Hello Appwrite', (string) $response['body']);

        $deployment = $this->deleteDeployment($siteId, $deploymentId2);
        $this->assertEquals(204, $deployment['headers']['status-code']);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEquals($deploymentId1, $site['body']['latestDeploymentId']);
        $this->assertEquals('ready', $site['body']['latestDeploymentStatus']);

        $deployment = $this->deleteDeployment($siteId, $deploymentId1);
        $this->assertEquals(204, $deployment['headers']['status-code']);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertEmpty($site['body']['latestDeploymentId']);
        $this->assertEmpty($site['body']['latestDeploymentCreatedAt']);
        $this->assertEmpty($site['body']['latestDeploymentStatus']);

        $this->cleanupSite($siteId);
    }

    public function testPreviewDomain(): void
    {
        $siteId = $this->setupSite([
            'buildRuntime' => 'node-22',
            'framework' => 'other',
            'name' => 'Authorized preview site',
            'siteId' => Id::unique(),
            'adapter' => 'static',
        ]);
        $this->assertNotEmpty($siteId);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('static'),
            'activate' => true
        ]);
        $this->assertNotEmpty($deploymentId);

        $domain = $this->getDeploymentDomain($deploymentId);
        $this->assertNotEmpty($domain);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact', followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);
        $this->assertStringContainsString('projectId=' . $this->getProject()['$id'], (string) $response['headers']['location']);
        $this->assertStringContainsString('origin=', (string) $response['headers']['location']);
        $this->assertStringContainsString('path=%2Fcontact', (string) $response['headers']['location']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ]), [
            'email' => $this->getRoot()['email'],
            'password' => 'password'
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertNotEmpty($session['cookies']['a_session_console']);
        $this->assertNotEmpty($session['body']['$id']);
        $cookie = 'a_session_console=' . $session['cookies']['a_session_console'];

        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
        ]), []);
        $this->assertEquals(201, $jwt['headers']['status-code']);
        $this->assertNotEmpty($jwt['body']['jwt']);

        $response = $proxyClient->call(Client::METHOD_GET, '/_appwrite/authorize', params: [
            'jwt' => $jwt['body']['jwt'],
            'path' => '/contact'
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertEquals('http://' . $domain . '/contact', $response['headers']['location']);
        $this->assertArrayHasKey('set-cookie', $response['headers']);
        $this->assertStringContainsString('a_jwt_console=', (string) $response['headers']['set-cookie']);
        // due to swoole update; no more httponly
        $this->assertStringContainsString('HttpOnly', (string) $response['headers']['set-cookie']);
        $this->assertStringContainsString('domain=' . $domain, (string) $response['headers']['set-cookie']);
        $this->assertStringContainsString('path=/', (string) $response['headers']['set-cookie']);
        $this->assertNotEmpty($response['cookies']['a_jwt_console']);
        $this->assertEquals($jwt['body']['jwt'], $response['cookies']['a_jwt_console']);

        $this->assertEventually(function () use ($proxyClient, $jwt) {
            $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
                'cookie' => 'a_jwt_console=' . $jwt['body']['jwt']
            ], followRedirects: false);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertStringContainsString("Contact page", (string) $response['body']);
            $this->assertStringContainsString("Preview by", (string) $response['body']);
        });

        // Success: Path defaults to the site root
        $response = $proxyClient->call(Client::METHOD_GET, '/_appwrite/authorize', params: [
            'jwt' => $jwt['body']['jwt']
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertEquals('http://' . $domain . '/', $response['headers']['location']);

        $response = $proxyClient->call(Client::METHOD_GET, '/_appwrite/authorize', params: [
            'jwt' => $jwt['body']['jwt'],
            'path' => ''
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertEquals('http://' . $domain . '/', $response['headers']['location']);

        // Failure: Path must be relative to the site root
        $paths = [
            ['contact'],
            'contact',
            'example.com',
            '@example.com',
            '.example.com',
            '-example.com',
            ':8080/contact',
            'https://example.com/contact',
            '//example.com/contact',
            '/\\example.com/contact',
            "/contact\r\nx-test: 1",
        ];
        foreach ($paths as $path) {
            $response = $proxyClient->call(Client::METHOD_GET, '/_appwrite/authorize', params: [
                'jwt' => $jwt['body']['jwt'],
                'path' => $path
            ], followRedirects: false);
            $message = \var_export($path, true);
            $this->assertEquals(400, $response['headers']['status-code'], $message);
            $this->assertArrayNotHasKey('location', $response['headers'], $message);
            $this->assertArrayNotHasKey('set-cookie', $response['headers'], $message);
        }

        // Failure: Membership not confirmed
        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $this->getProject()['$id'], [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
        ]);
        $this->assertSame(200, $project['headers']['status-code']);
        $teamId = $project['body']['teamId'];

        $inviteeEmail = \uniqid() . 'invitee@appwrite.io';
        $invitee = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => Id::unique(),
            'email' => $inviteeEmail,
            'password' => 'password',
        ]);
        $this->assertSame(201, $invitee['headers']['status-code']);

        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $teamId,
        ], [
            'email' => $inviteeEmail,
            'roles' => ['developer'],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $membership['headers']['status-code']);
        $this->assertFalse($membership['body']['confirm']);

        $inviteeSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'email' => $inviteeEmail,
            'password' => 'password',
        ]);
        $this->assertSame(201, $inviteeSession['headers']['status-code']);

        $inviteeJwt = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $inviteeSession['cookies']['a_session_console'],
            'x-appwrite-project' => 'console',
        ], []);
        $this->assertSame(201, $inviteeJwt['headers']['status-code']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
            'cookie' => 'a_jwt_console=' . $inviteeJwt['body']['jwt']
        ], followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);

        // Failure: Confirmed membership for another project only
        $otherProjectId = Id::unique();
        $scopedEmail = \uniqid() . 'scoped@appwrite.io';
        $scopedUser = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => Id::unique(),
            'email' => $scopedEmail,
            'password' => 'password',
        ]);
        $this->assertSame(201, $scopedUser['headers']['status-code']);

        $scopedMembership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $teamId,
        ], [
            'email' => $scopedEmail,
            'roles' => ['project-' . $otherProjectId . '-developer'],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $scopedMembership['headers']['status-code']);
        $this->assertFalse($scopedMembership['body']['confirm']);

        $invite = $this->getLastEmailByAddress($scopedEmail, function (array $email): void {
            $this->assertStringContainsString('/join-us', (string) ($email['html'] ?? ''));
        });
        $tokens = $this->extractQueryParamsFromEmailLink($invite['html']);

        // Signed in, as accepting signed out claims the unverified account and revokes its password
        $scopedSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'email' => $scopedEmail,
            'password' => 'password',
        ]);
        $this->assertSame(201, $scopedSession['headers']['status-code']);

        $confirm = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $scopedMembership['body']['$id'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $scopedSession['cookies']['a_session_console'],
            'x-appwrite-project' => 'console',
        ], [
            'userId' => $tokens['userId'],
            'secret' => $tokens['secret'],
        ]);
        $this->assertSame(200, $confirm['headers']['status-code']);
        $this->assertTrue($confirm['body']['confirm']);

        $scopedJwt = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $scopedSession['cookies']['a_session_console'],
            'x-appwrite-project' => 'console',
        ], []);
        $this->assertSame(201, $scopedJwt['headers']['status-code']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
            'cookie' => 'a_jwt_console=' . $scopedJwt['body']['jwt']
        ], followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);

        // Success: Same member after granting this project's developer role
        $roleUpdate = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $scopedMembership['body']['$id'], [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $teamId,
        ], [
            'roles' => ['project-' . $this->getProject()['$id'] . '-developer'],
        ]);
        $this->assertSame(200, $roleUpdate['headers']['status-code']);

        $this->assertEventually(function () use ($proxyClient, $scopedJwt) {
            $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
                'cookie' => 'a_jwt_console=' . $scopedJwt['body']['jwt']
            ], followRedirects: false);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertStringContainsString('Contact page', (string) $response['body']);
            $this->assertStringContainsString('Preview by', (string) $response['body']);
        });

        // Failure: Session missing (old bad, new ok)
        $session = $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
        ]), []);
        $this->assertEquals(204, $session['headers']['status-code']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
            'cookie' => 'a_jwt_console=' . $jwt['body']['jwt']
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);

        // Failure: Blocked user (must not use getRoot(); blocking poisons later tests in this worker)
        $blockedEmail = \uniqid() . 'blocked-preview@appwrite.io';
        $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => Id::unique(),
            'email' => $blockedEmail,
            'password' => 'password',
        ]);

        $adminCookie = 'a_session_console=' . $this->getRoot()['session'];
        $blockedMembership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $adminCookie,
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $teamId,
        ], [
            'email' => $blockedEmail,
            'roles' => ['developer'],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $blockedMembership['headers']['status-code']);

        $invite = $this->getLastEmailByAddress($blockedEmail, function (array $email): void {
            $this->assertStringContainsString('/join-us', (string) ($email['html'] ?? ''));
        });
        $tokens = $this->extractQueryParamsFromEmailLink($invite['html']);

        $blockedSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'email' => $blockedEmail,
            'password' => 'password',
        ]);
        $this->assertSame(201, $blockedSession['headers']['status-code']);

        $confirm = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $blockedMembership['body']['$id'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $blockedSession['cookies']['a_session_console'],
            'x-appwrite-project' => 'console',
        ], [
            'userId' => $tokens['userId'],
            'secret' => $tokens['secret'],
        ]);
        $this->assertSame(200, $confirm['headers']['status-code']);

        $cookie = 'a_session_console=' . $blockedSession['cookies']['a_session_console'];
        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
        ]), []);
        $this->assertEquals(201, $jwt['headers']['status-code']);
        $this->assertNotEmpty($jwt['body']['jwt']);

        $this->assertEventually(function () use ($proxyClient, $jwt) {
            $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
                'cookie' => 'a_jwt_console=' . $jwt['body']['jwt']
            ], followRedirects: false);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertStringContainsString("Contact page", (string) $response['body']);
            $this->assertStringContainsString("Preview by", (string) $response['body']);
        });

        $user = $this->client->call(Client::METHOD_PATCH, '/account/status', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
        ]), []);
        $this->assertEquals(200, $user['headers']['status-code']);
        $this->assertFalse($user['body']['status']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
            'cookie' => 'a_jwt_console=' . $jwt['body']['jwt']
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);

        // Failure: Membership missing
        $email = \uniqid() . 'newuser@appwrite.io';
        $user = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password'
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertNotEmpty($session['cookies']['a_session_console']);
        $cookie = 'a_session_console=' . $session['cookies']['a_session_console'];

        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
        ]), []);
        $this->assertEquals(201, $jwt['headers']['status-code']);
        $this->assertNotEmpty($jwt['body']['jwt']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact', headers: [
            'cookie' => 'a_jwt_console=' . $jwt['body']['jwt']
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/auth/preview', (string) $response['headers']['location']);

        $this->cleanupSite($siteId);
    }

    public function testPreviewCookies(): void
    {
        $siteId = '';

        try {
            $siteId = $this->setupSite([
                'siteId' => Id::unique(),
                'name' => 'SSR preview cookies',
                'framework' => 'astro',
                'adapter' => 'ssr',
                'buildRuntime' => 'node-22',
                'outputDirectory' => './dist',
                'buildCommand' => 'npm run build',
                'installCommand' => 'npm ci',
                'fallbackFile' => '',
            ]);

            $deploymentId = $this->setupDeployment($siteId, [
                'code' => $this->packageSite('astro'),
                'activate' => 'true',
            ]);

            $domain = $this->getDeploymentDomain($deploymentId);
            $this->assertNotEmpty($domain);

            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
            ], [
                'email' => $this->getRoot()['email'],
                'password' => 'password',
            ]);
            $this->assertSame(201, $session['headers']['status-code']);
            $secret = $session['cookies']['a_session_console'];

            $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'cookie' => 'a_session_console=' . $secret,
                'x-appwrite-project' => 'console',
            ], []);
            $this->assertSame(201, $jwt['headers']['status-code']);

            $proxyClient = new Client();
            $proxyClient->setEndpoint('http://' . $domain);

            $cookie = \implode('; ', [
                'a_jwt_console=' . $jwt['body']['jwt'],
                'a_session_console=' . $secret,
                'a_session_console_legacy=' . $secret,
                'a_session_' . $this->getProject()['$id'] . '=' . $secret,
                'a_session_' . $this->getProject()['$id'] . '_legacy=' . $secret,
                'theme=dark',
            ]);

            $this->assertEventually(function () use ($proxyClient, $cookie, $secret) {
                $response = $proxyClient->call(Client::METHOD_GET, '/cookie-header', [
                    'cookie' => $cookie,
                    'x-fallback-cookies' => \json_encode(['a_session_console' => $secret]),
                ], followRedirects: false);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertSame('theme=dark', $response['body']['cookie']);
                $this->assertNull($response['body']['fallbackCookies']);
            });
        } finally {
            if ($siteId !== '') {
                $this->cleanupSite($siteId);
            }
        }
    }

    public function testInvalidSSRSource(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Astro SSR Site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'npm run build',
            'installCommand' => 'npm ci',
        ]);

        $this->assertNotEmpty($siteId);

        $site = $this->getSite($siteId);
        $this->assertEquals(200, $site['headers']['status-code']);
        $this->assertArrayHasKey('adapter', $site['body']);
        $this->assertEquals('ssr', $site['body']['adapter']);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('astro-static'),
            'activate' => true
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $deploymentId = $deployment['body']['$id'];
        $this->assertNotEmpty($deploymentId);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('failed', $deployment['body']['status'], 'Deployment status is failed, deployment: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
        }, 100000, 500);

        $this->cleanupSite($siteId);
    }

    public function testDomainForFailedDeployment(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Test Site',
            'framework' => 'astro',
            'buildRuntime' => 'node-22',
            'buildCommand' => 'cd random'
        ]);

        $this->assertNotEmpty($siteId);

        $domain = $this->setupSiteDomain($siteId);
        $this->assertNotEmpty($domain);
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('astro'),
            'activate' => true
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $deploymentId = $deployment['body']['$id'];
        $this->assertNotEmpty($deploymentId);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('failed', $deployment['body']['status'], json_encode($deployment['body'], JSON_PRETTY_PRINT));
        }, 100000, 500);

        $response = $proxyClient->call(Client::METHOD_GET, '/');
        $this->assertStringContainsString('This page is empty, activate a deployment to make it live.', (string) $response['body']);

        $this->cleanupSite($siteId);
    }

    public function testPermanentRedirect(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Sub project site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './'
        ]);
        $this->assertNotEmpty($siteId);

        $domain = $this->setupSiteDomain($siteId);
        $this->assertNotEmpty($domain);

        $deploymentId = $this->setupDeployment($siteId, [
            'code' => $this->packageSite('sub-directories'),
            'activate' => 'true'
        ]);
        $this->assertNotEmpty($deploymentId);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $this->assertEventually(function () use ($proxyClient) {
            $response = $proxyClient->call(Client::METHOD_GET, '/');
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertStringContainsString('Sub-directory index', (string) $response['body']);
        }, 30000, 500);

        $this->assertEventually(function () use ($proxyClient) {
            $response1 = $proxyClient->call(Client::METHOD_GET, '/project1');
            $this->assertEquals(200, $response1['headers']['status-code']);
            $this->assertStringContainsString('Sub-directory project1', (string) $response1['body']);
        }, 30000, 500);

        $response2 = $proxyClient->call(Client::METHOD_GET, '/project1/');
        $this->assertEquals(200, $response2['headers']['status-code']);
        $this->assertStringContainsString('Sub-directory project1', (string) $response2['body']);
        $this->cleanupSite($siteId);
    }

    #[Retry(count: 3)]
    public function testErrorPages(): void
    {
        // non-existent domain page
        $domain = 'non-existent-page.sites.localhost';
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/');

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertStringContainsString('Nothing is here yet', (string) $response['body']);
        $this->assertStringContainsString('Start with this domain', (string) $response['body']);

        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Static site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'buildCommand' => 'sleep 5 && cd non-existing-directory',
        ]);
        $this->assertNotEmpty($siteId);

        $domain = $this->setupSiteDomain($siteId);

        // test canceled deployment error page
        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'true'
        ]);
        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);

        $deployment = $this->cancelDeployment($siteId, $deploymentId);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertEquals('canceled', $deployment['body']['status']);

        $deploymentDomain = $this->getDeploymentDomain($deploymentId);
        $this->assertNotEmpty($deploymentDomain);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $deploymentDomain);
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->createPreviewKey($deploymentDomain, $deploymentId),
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $deployment = $this->getDeployment($siteId, $deploymentId);
        $status = $deployment['body']['status'] ?? '';
        $expectedMessage = match ($status) {
            'failed' => 'Deployment build failed',
            'canceled' => 'Deployment build canceled',
            default => 'Deployment is still building',
        };
        $this->assertStringContainsString($expectedMessage, (string) $response['body']);
        $expectedCta = match ($status) {
            'failed' => 'View logs',
            'canceled' => 'View deployments',
            default => 'Reload',
        };
        $this->assertStringContainsString($expectedCta, (string) $response['body']);

        // check site domain for no active deployments
        $proxyClient->setEndpoint('http://' . $domain);
        $response = $proxyClient->call(Client::METHOD_GET, '/');
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertStringContainsString('No active deployments', (string) $response['body']);
        $this->assertStringContainsString('View deployments', (string) $response['body']);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('static-single-file'),
            'activate' => 'true'
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';
        $this->assertNotEmpty($deploymentId);

        $deploymentDomain = $this->getDeploymentDomain($deploymentId);
        $this->assertNotEmpty($deploymentDomain);

        $proxyClient->setEndpoint('http://' . $deploymentDomain);
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);

        // deployment is still building error page
        $apiKey = $this->createPreviewKey($deploymentDomain, $deploymentId);
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertStringContainsString("Deployment is still building", (string) $response['body']);
        $this->assertStringContainsString("View logs", (string) $response['body']);
        $this->assertStringContainsString("Reload", (string) $response['body']);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);

            $this->assertEquals('failed', $deployment['body']['status']);
        }, 120000, 500);

        // deployment failed error page
        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false, headers: [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertStringContainsString("Deployment build failed", (string) $response['body']);
        $this->assertStringContainsString("View logs", (string) $response['body']);

        $this->cleanupSite($siteId);
    }

    public function testEmptySiteSource(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Empty source site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
        ]);
        $this->assertNotEmpty($siteId);

        // Prepare empty site folder
        // We cant use .gitkeep, because that would make deployment non-empty
        $stdout = '';
        $stderr = '';
        $folderPath = realpath(__DIR__ . '/../../../resources/sites') . '/empty';
        Console::execute((new Command('mkdir'))->flag('-p')->argument($folderPath), '', $stdout, $stderr);

        $deployment = $this->createDeployment($siteId, [
            'code' => $this->packageSite('empty'),
            'activate' => true
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code']);

        $deploymentId = $deployment['body']['$id'];
        $this->assertNotEmpty($deploymentId);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $deployment = $this->getDeployment($siteId, $deploymentId);
            $this->assertEquals('failed', $deployment['body']['status'], 'Deployment status does not match: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
            $this->assertStringContainsString('Error:', (string) $deployment['body']['buildLogs'], 'Deployment logs do not match: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
        }, 100000, 500);

        $this->cleanupSite($siteId);
    }

    public function testSiteDeploymentRetention(): void
    {
        $siteIds = [];

        // Default
        $response = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Test retention site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['deploymentRetention']);
        $siteIds[] = $response['body']['$id'];

        $response = $this->getSite($response['body']['$id']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['deploymentRetention']);

        // Success values
        $response = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Test retention site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'deploymentRetention' => 0
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['deploymentRetention']);
        $siteIds[] = $response['body']['$id'];

        $response = $this->getSite($response['body']['$id']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['deploymentRetention']);

        $response = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Test retention site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'deploymentRetention' => 180
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame(180, $response['body']['deploymentRetention']);
        $siteIds[] = $response['body']['$id'];

        $response = $this->getSite($response['body']['$id']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(180, $response['body']['deploymentRetention']);

        // Failure values
        $response = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Test retention site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'deploymentRetention' => 999999
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Test retention site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'deploymentRetention' => -1
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        // Update flow
        $response = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Test retention site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'deploymentRetention' => 180
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame(180, $response['body']['deploymentRetention']);
        $siteIds[] = $response['body']['$id'];
        $siteIdToUpdate = $response['body']['$id'];

        $response = $this->updateSite([
            '$id' => $siteIdToUpdate,
            'name' => 'Test retention site',
            'framework' => 'other',
            'deploymentRetention' => 90
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(90, $response['body']['deploymentRetention']);

        $response = $this->getSite($siteIdToUpdate);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(90, $response['body']['deploymentRetention']);

        $response = $this->updateSite([
            '$id' => $siteIdToUpdate,
            'name' => 'Test retention site',
            'framework' => 'other',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(90, $response['body']['deploymentRetention']);

        $response = $this->getSite($siteIdToUpdate);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(90, $response['body']['deploymentRetention']);

        // Failed update flow
        $response = $this->updateSite([
            '$id' => $siteIdToUpdate,
            'name' => 'Test retention site',
            'framework' => 'other',
            'deploymentRetention' => -1
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->updateSite([
            '$id' => $siteIdToUpdate,
            'name' => 'Test retention site',
            'framework' => 'other',
            'deploymentRetention' => 999999
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        foreach ($siteIds as $siteId) {
            $this->cleanupSite($siteId);
        }
    }

    public function testCreateVcsDeploymentWithoutInstallation(): void
    {
        $site = $this->createSite([
            'siteId' => Id::unique(),
            'name' => 'Test VCS No Installation',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);

        $this->assertEquals(201, $site['headers']['status-code']);
        $siteId = $site['body']['$id'];

        /**
         * Test for FAILURE
         */
        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments/vcs', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'type' => 'branch',
            'reference' => 'main',
        ]);

        $this->assertEquals(404, $deployment['headers']['status-code']);
        $this->assertEquals('installation_not_found', $deployment['body']['type']);

        $this->cleanupSite($siteId);
    }

    public function testCreateDeploymentRejectsPathTraversalId(): void
    {
        $siteId = $this->setupSite([
            'siteId' => Id::unique(),
            'name' => 'Test Traversal Deployment Id',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);

        $code = $this->packageSite('static');
        $size = \filesize($code->getFilename());

        // A `..` deployment id escapes the per-project storage root (CWE-22).
        // The chunked-upload branch reads x-appwrite-id as the on-disk name, so
        // it must be UID-validated exactly like Storage file uploads are.
        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes 0-' . ($size - 1) . '/' . $size,
            'x-appwrite-id' => '../../../tmp/appwrite-poc',
        ], $this->getHeaders()), [
            'code' => $code,
            'activate' => 'true',
        ]);

        $this->assertEquals(400, $deployment['headers']['status-code']);
        $this->assertEquals(Exception::STORAGE_INVALID_APPWRITE_ID, $deployment['body']['type']);

        // The rejection must happen before anything is written: no poisoned
        // deployment row is persisted for the traversal id.
        $deployments = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/deployments', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $deployments['headers']['status-code']);
        $this->assertEquals(0, $deployments['body']['total']);

        $this->cleanupSite($siteId);
    }

    public function testTemplateDeploymentIsManagedWithAProjectKey(): void
    {
        $this->assertTemplateDeploymentIsManageable();
    }
}
