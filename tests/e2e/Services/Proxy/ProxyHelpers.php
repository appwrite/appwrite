<?php

namespace Tests\E2E\Services\Proxy;

use Appwrite\ID;
use Appwrite\Tests\Async;
use CURLFile;
use Tests\E2E\Client;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\System\System;

trait ProxyHelpers
{
    use Async;

    protected function listRules(array $params = []): mixed
    {
        $rule = $this->client->call(Client::METHOD_GET, '/proxy/rules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $rule;
    }

    protected function createAPIRule(string $domain): mixed
    {
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => $domain,
        ]);

        return $rule;
    }

    protected function updateRuleStatus(string $ruleId): mixed
    {
        $rule = $this->client->call(Client::METHOD_PATCH, '/proxy/rules/' . $ruleId . '/status', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        return $rule;
    }

    protected function createSiteRule(string $domain, string $siteId, string $branch = ''): mixed
    {
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/site', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => $domain,
            'siteId' => $siteId,
            'branch' => $branch,
        ]);

        return $rule;
    }

    protected function getRule(string $ruleId): mixed
    {
        $rule = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        return $rule;
    }

    protected function createRedirectRule(string $domain, string $url, int $statusCode, string $resourceType, string $resourceId): mixed
    {
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/redirect', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => $domain,
            'url' => $url,
            'statusCode' => $statusCode,
            'resourceType' => $resourceType,
            'resourceId' => $resourceId,
        ]);

        return $rule;
    }

    protected function createFunctionRule(string $domain, string $functionId, string $branch = ''): mixed
    {
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/function', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => $domain,
            'functionId' => $functionId,
            'branch' => $branch,
        ]);

        return $rule;
    }

    protected function updateSiteRule(string $ruleId, string $siteId, string $branch = ''): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/proxy/rules/' . $ruleId . '/site', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'siteId' => $siteId,
            'branch' => $branch,
        ]);
    }

    protected function updateFunctionRule(string $ruleId, string $functionId, string $branch = ''): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/proxy/rules/' . $ruleId . '/function', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'functionId' => $functionId,
            'branch' => $branch,
        ]);
    }

    protected function updateRedirectRule(string $ruleId, string $url, int $statusCode, string $resourceType, string $resourceId): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/proxy/rules/' . $ruleId . '/redirect', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'url' => $url,
            'statusCode' => $statusCode,
            'resourceType' => $resourceType,
            'resourceId' => $resourceId,
        ]);
    }

    protected function deleteRule(string $ruleId): mixed
    {
        $rule = $this->client->call(Client::METHOD_DELETE, '/proxy/rules/' . $ruleId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        return $rule;
    }

    protected function setupAPIRule(string $domain): string
    {
        $rule = $this->createAPIRule($domain);

        $this->assertEquals(201, $rule['headers']['status-code'], 'Failed to setup rule: ' . \json_encode($rule));

        return $rule['body']['$id'];
    }

    protected function setupRedirectRule(string $domain, string $url, int $statusCode, string $resourceType, string $resourceId): string
    {
        $rule = $this->createRedirectRule($domain, $url, $statusCode, $resourceType, $resourceId);

        $this->assertEquals(201, $rule['headers']['status-code'], 'Failed to setup rule: ' . \json_encode($rule));

        return $rule['body']['$id'];
    }

    protected function setupFunctionRule(string $domain, string $functionId, string $branch = ''): string
    {
        $rule = $this->createFunctionRule($domain, $functionId, $branch);

        $this->assertEquals(201, $rule['headers']['status-code'], 'Failed to setup rule: ' . \json_encode($rule));

        return $rule['body']['$id'];
    }

    protected function setupSiteRule(string $domain, string $siteId, string $branch = ''): string
    {
        $rule = $this->createSiteRule($domain, $siteId, $branch);

        $this->assertEquals(201, $rule['headers']['status-code'], 'Failed to setup rule: ' . \json_encode($rule));

        return $rule['body']['$id'];
    }

    protected function cleanupRule(string $ruleId): void
    {
        $rule = $this->deleteRule($ruleId);
        $this->assertEquals(204, $rule['headers']['status-code'], 'Failed to cleanup rule: ' . \json_encode($rule));
    }

    protected function cleanupSite(string $siteId): void
    {
        $site = $this->client->call(Client::METHOD_DELETE, '/sites/' . $siteId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $site['headers']['status-code'], 'Failed to cleanup site: ' . \json_encode($site));
    }

    protected function cleanupFunction(string $functionId): void
    {
        $function = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $function['headers']['status-code'], 'Failed to cleanup function: ' . \json_encode($function));
    }

    /**
     * Get or create the project with a fixed ID, the one a DNS fixture's ownership TXT record names
     *
     * @return array<string, mixed>
     */
    protected function setupFixedProject(string $projectId): array
    {
        $headers = $this->getConsoleHeaders();

        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, $headers);
        if ($project['headers']['status-code'] === 200) {
            return $project['body'];
        }

        $team = $this->createTeamFixture($headers, [
            'teamId' => ID::unique(),
            'name' => 'Proxy Fixed Project Team',
        ]);
        $this->assertSame(200, $team['headers']['status-code'], 'Failed to setup team: ' . \json_encode($team));

        $project = $this->client->call(Client::METHOD_POST, '/projects', $headers, [
            'projectId' => $projectId,
            'region' => System::getEnv('_APP_REGION', 'default'),
            'name' => 'Proxy Fixed Project',
            'teamId' => $team['body']['$id'],
        ]);
        $this->assertSame(201, $project['headers']['status-code'], 'Failed to setup project ' . $projectId . ': ' . \json_encode($project));

        return $project['body'];
    }

    protected function cleanupFixedProject(string $projectId): void
    {
        $headers = $this->getConsoleHeaders();

        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, $headers);
        $this->assertSame(200, $project['headers']['status-code'], 'Failed to get project: ' . \json_encode($project));
        $teamId = $project['body']['teamId'];

        $project = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, $headers);
        $this->assertSame(204, $project['headers']['status-code'], 'Failed to cleanup project: ' . \json_encode($project));

        $team = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId, $headers);
        $this->assertSame(204, $team['headers']['status-code'], 'Failed to cleanup team: ' . \json_encode($team));
    }

    protected function createAPIRuleFor(string $projectId, string $domain): mixed
    {
        return $this->client->call(Client::METHOD_POST, '/proxy/rules/api', $this->getAdminHeaders($projectId), [
            'domain' => $domain,
        ]);
    }

    protected function getRuleFor(string $projectId, string $ruleId): mixed
    {
        return $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, $this->getAdminHeaders($projectId));
    }

    protected function updateRuleStatusFor(string $projectId, string $ruleId): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/proxy/rules/' . $ruleId . '/status', $this->getAdminHeaders($projectId));
    }

    protected function cleanupRuleFor(string $projectId, string $ruleId): void
    {
        $rule = $this->client->call(Client::METHOD_DELETE, '/proxy/rules/' . $ruleId, $this->getAdminHeaders($projectId));
        $this->assertSame(204, $rule['headers']['status-code'], 'Failed to cleanup rule: ' . \json_encode($rule));
    }

    /**
     * @return array<string, string>
     */
    private function getConsoleHeaders(): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];
    }

    /**
     * @return array<string, string>
     */
    private function getAdminHeaders(string $projectId): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ];
    }

    protected function setupSite(): mixed
    {
        // Site
        $site = $this->client->call(Client::METHOD_POST, '/sites', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'siteId' => ID::unique(),
            'name' => 'Proxy site',
            'framework' => 'other',
            'adapter' => 'static',
            'buildRuntime' => 'static-1',
            'outputDirectory' => './',
            'buildCommand' => '',
            'installCommand' => '',
            'fallbackFile' => '',
        ]);

        $this->assertEquals($site['headers']['status-code'], 201, 'Setup site failed with status code: ' . $site['headers']['status-code'] . ' and response: ' . json_encode($site['body'], JSON_PRETTY_PRINT));

        $siteId = $site['body']['$id'];

        // Deployment
        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'code' => $this->packageSite('static'),
            'activate' => 'true'
        ]);

        $this->assertEquals($deployment['headers']['status-code'], 202, 'Setup deployment failed with status code: ' . $deployment['headers']['status-code'] . ' and response: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
        $deploymentId = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $site = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals($deploymentId, $site['body']['deploymentId'], 'Deployment is not activated, deployment: ' . json_encode($site['body'], JSON_PRETTY_PRINT));
        }, 120000, 500);

        return ['siteId' => $siteId, 'deploymentId' => $deploymentId];
    }

    protected function setupFunction(): mixed
    {
        // Function
        $function = $this->client->call(Client::METHOD_POST, '/functions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'functionId' => ID::unique(),
            'runtime' => 'node-22',
            'name' => 'Proxy Function',
            'entrypoint' => 'index.js',
            'commands' => '',
            'execute' => ['any']
        ]);

        $this->assertEquals($function['headers']['status-code'], 201, 'Setup function failed with status code: ' . $function['headers']['status-code'] . ' and response: ' . json_encode($function['body'], JSON_PRETTY_PRINT));

        $functionId = $function['body']['$id'];

        // Deployment
        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'code' => $this->packageFunction('basic'),
            'activate' => 'true'
        ]);

        $this->assertEquals($deployment['headers']['status-code'], 202, 'Setup deployment failed with status code: ' . $deployment['headers']['status-code'] . ' and response: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
        $deploymentId = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($functionId, $deploymentId) {
            $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertEquals($deploymentId, $function['body']['deploymentId'], 'Deployment is not activated, deployment: ' . json_encode($function['body'], JSON_PRETTY_PRINT));
        }, 100000, 500);

        return ['functionId' => $functionId, 'deploymentId' => $deploymentId];
    }

    private function packageSite(string $site): CURLFile
    {
        $stdout = '';
        $stderr = '';

        $folderPath = realpath(__DIR__ . '/../../../resources/sites') . "/$site";
        // Parallel tests must not truncate an archive another upload is reading.
        $tarPath = \sys_get_temp_dir() . '/appwrite-site-' . $site . '-' . \getmypid() . '-' . \uniqid('', true) . '.tar.gz';

        $tar = (new Command('tar'))
            ->option('--exclude', 'code.tar.gz')
            ->option('--exclude', 'node_modules')
            ->flag('-czf')
            ->argument($tarPath)
            ->option('-C', $folderPath)
            ->argument('.');
        Console::execute($tar, '', $stdout, $stderr);

        if (filesize($tarPath) > 1024 * 1024 * 5) {
            throw new \Exception('Code package is too large. Use the chunked upload method instead.');
        }

        register_shutdown_function(static function () use ($tarPath) {
            if (\is_file($tarPath)) {
                @\unlink($tarPath);
            }
        });

        return new CURLFile($tarPath, 'application/x-gzip', 'code.tar.gz');
    }

    private function packageFunction(string $function): CURLFile
    {
        $stdout = '';
        $stderr = '';

        $folderPath = realpath(__DIR__ . '/../../../resources/functions') . "/$function";
        // Parallel tests must not truncate an archive another upload is reading.
        $tarPath = \sys_get_temp_dir() . '/appwrite-function-' . $function . '-' . \getmypid() . '-' . \uniqid('', true) . '.tar.gz';

        $tar = (new Command('tar'))
            ->option('--exclude', 'code.tar.gz')
            ->option('--exclude', 'node_modules')
            ->flag('-czf')
            ->argument($tarPath)
            ->option('-C', $folderPath)
            ->argument('.');
        Console::execute($tar, '', $stdout, $stderr);

        if (filesize($tarPath) > 1024 * 1024 * 5) {
            throw new \Exception('Code package is too large. Use the chunked upload method instead.');
        }

        register_shutdown_function(static function () use ($tarPath) {
            if (\is_file($tarPath)) {
                @\unlink($tarPath);
            }
        });

        return new CURLFile($tarPath, 'application/x-gzip', 'code.tar.gz');
    }
}
