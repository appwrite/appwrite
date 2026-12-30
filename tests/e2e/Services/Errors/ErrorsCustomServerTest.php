<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Errors;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\Functions\FunctionsBase;
use Tests\E2E\Services\Sites\SitesBase;
use Utopia\Database\Id;
use Utopia\DSN\DSN;
use Utopia\System\System;

final class ErrorsCustomServerTest extends Scope
{
    use ErrorsBase;
    use ProjectCustom;
    use SideServer;
    use FunctionsBase, SitesBase {
        FunctionsBase::cancelDeployment insteadof SitesBase;
        FunctionsBase::createDeployment insteadof SitesBase;
        FunctionsBase::createDuplicateDeployment insteadof SitesBase;
        FunctionsBase::createTemplateDeployment insteadof SitesBase;
        FunctionsBase::createVariable insteadof SitesBase;
        FunctionsBase::deleteDeployment insteadof SitesBase;
        FunctionsBase::getDeployment insteadof SitesBase;
        FunctionsBase::getDeploymentDownload insteadof SitesBase;
        FunctionsBase::getEnabledSpecification insteadof SitesBase;
        FunctionsBase::getTemplate insteadof SitesBase;
        FunctionsBase::listDeployments insteadof SitesBase;
        FunctionsBase::listSpecifications insteadof SitesBase;
        FunctionsBase::setupDeployment insteadof SitesBase;
        FunctionsBase::updateVariable insteadof SitesBase;
        SitesBase::setupDeployment as setupSiteDeployment;
    }

    public function getHeaders(): array
    {
        return ['x-appwrite-key' => $this->getNewKey(['errors.write'])];
    }

    public function testCreateEventWithoutScope(): void
    {
        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['errors.read']),
        ], [
            'message' => 'a',
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
    }

    public function testCreateFunctionErrorEvent(): void
    {
        $functionId = '';

        try {
            $functionId = $this->setupFunction([
                'functionId' => Id::unique(),
                'name' => 'Throwing function',
                'runtime' => 'node-22',
                'entrypoint' => 'index.js',
                'timeout' => 60,
            ]);
            $deploymentId = $this->setupDeployment($functionId, [
                'code' => $this->packageFunction('exception'),
                'activate' => true,
            ]);

            /**
             * Test for SUCCESS
             */
            // A synchronous run is reported by the API, an asynchronous one by worker-functions.
            foreach ([false, true] as $async) {
                $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ], ['async' => $async]);
                $this->assertSame($async ? 202 : 201, $execution['headers']['status-code']);
                $executionId = $execution['body']['$id'];

                $this->assertEventually(function () use ($executionId, $functionId, $deploymentId) {
                    $event = $this->errorEvent($executionId);
                    $this->assertSame('function', $event['resourceType']);
                    $this->assertSame($functionId, $event['resourceId']);
                    $this->assertSame($deploymentId, $event['release']);
                    $this->assertSame($deploymentId, $event['deploymentId']);
                    $this->assertSame('TypeError', $event['type']);
                    $this->assertSame('Order total is not a number', $event['value']);
                    $this->assertSame('error', $event['level']);
                    $this->assertNotEmpty($event['issueId']);
                }, 120_000, 1_000);
            }
        } finally {
            if ($functionId !== '') {
                $this->cleanupFunction($functionId);
            }
        }
    }

    public function testCreateSiteErrorEvent(): void
    {
        $siteId = '';

        try {
            $siteId = $this->setupSite([
                'siteId' => Id::unique(),
                'name' => 'SSR site errors',
                'framework' => 'astro',
                'adapter' => 'ssr',
                'buildRuntime' => 'node-22',
                'outputDirectory' => './dist',
                'buildCommand' => 'npm run build',
                'installCommand' => 'npm ci',
                'fallbackFile' => '',
            ]);
            $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/site', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'domain' => Id::unique() . '.' . \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0],
                'siteId' => $siteId,
            ]);
            $this->assertSame(201, $rule['headers']['status-code']);
            $deploymentId = $this->setupSiteDeployment($siteId, [
                'code' => $this->packageSite('astro'),
                'activate' => 'true',
            ]);

            /**
             * Test for SUCCESS
             */
            // The page writes to stderr while it renders, which is reported as a warning.
            $proxy = new Client();
            $proxy->setEndpoint('http://' . $rule['body']['domain']);
            $logId = '';
            $this->assertEventually(function () use ($proxy, &$logId) {
                $response = $proxy->call(Client::METHOD_GET, '/logs-inline');
                $this->assertSame(200, $response['headers']['status-code']);
                $logId = $response['headers']['x-appwrite-log-id'] ?? '';
                $this->assertNotEmpty($logId);
            });

            $this->assertEventually(function () use ($logId, $siteId, $deploymentId) {
                $event = $this->errorEvent($logId);
                $this->assertSame('site', $event['resourceType']);
                $this->assertSame($siteId, $event['resourceId']);
                $this->assertSame($deploymentId, $event['release']);
                $this->assertSame('warning', $event['level']);
                $this->assertNotEmpty($event['issueId']);
            }, 120_000, 1_000);
        } finally {
            if ($siteId !== '') {
                $this->cleanupSite($siteId);
            }
        }
    }

    /**
     * The stored event of an execution, read from ClickHouse: the issues API is not part of this stack yet.
     *
     * @return array<string, mixed>
     */
    private function errorEvent(string $executionId): array
    {
        $connection = System::getEnv('_APP_CONNECTIONS_DB_ERRORS', '')
            ?: System::getEnv('_APP_CONNECTIONS_DB_EXECUTIONS', '')
            ?: System::getEnv('_APP_CONNECTIONS_DB_USAGE', '');
        $dsn = new DSN($connection);
        $query = 'SELECT resourceType, resourceId, release, deploymentId, executionId, issueId, type, value, level'
            . ' FROM errors_events WHERE executionId = {execution:String} LIMIT 1 FORMAT JSON';
        $handle = \curl_init('http://' . $dsn->getHost() . ':' . $dsn->getPort() . '/?' . \http_build_query([
            'database' => \ltrim($dsn->getPath(), '/'),
            'param_execution' => $executionId,
        ]));
        \curl_setopt_array($handle, [
            CURLOPT_POST => true,
            CURLOPT_POSTFIELDS => $query,
            CURLOPT_USERPWD => $dsn->getUser() . ':' . $dsn->getPassword(),
            CURLOPT_RETURNTRANSFER => true,
        ]);
        $body = \curl_exec($handle);
        $this->assertSame(200, \curl_getinfo($handle, CURLINFO_RESPONSE_CODE), 'ClickHouse refused: ' . \var_export($body, true));
        $rows = \json_decode((string) $body, true)['data'] ?? [];
        $this->assertNotEmpty($rows, 'No error event for execution ' . $executionId);

        return $rows[0];
    }
}
