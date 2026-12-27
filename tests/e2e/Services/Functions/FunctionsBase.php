<?php

namespace Tests\E2E\Services\Functions;

use Appwrite\Tests\Async;
use Appwrite\Tests\Async\Exceptions\Critical;
use CURLFile;
use Tests\E2E\Client;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\System\System;

trait FunctionsBase
{
    use Async;

    protected string $stdout = '';
    protected string $stderr = '';

    /**
     * Retry an API call on transient 401 auth errors.
     * CI can intermittently fail API key lookups under load,
     * especially on MongoDB when the database is recovering.
     */
    protected function callWithAuthRetry(string $method, string $path, array $headers, mixed $params = []): array
    {
        $maxRetries = 10;
        $response = null;

        for ($attempt = 1; $attempt <= $maxRetries; $attempt++) {
            // Refresh project credentials after several failed attempts
            if ($attempt === 5) {
                $project = $this->getProject(true);
                $headers['x-appwrite-project'] = $project['$id'];
                $headers['x-appwrite-key'] = $project['apiKey'];
            }

            $response = $this->client->call($method, $path, array_merge($headers), $params);

            if ($response['headers']['status-code'] !== 401) {
                return $response;
            }

            if ($attempt < $maxRetries) {
                \sleep(\min($attempt, 3));
            }
        }

        return $response;
    }

    /**
     * Sends the test's further requests straight to Rust when the Rust endpoint is set.
     */
    protected function useRust(): void
    {
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust === '') {
            return;
        }

        // The project and its user are created on the usual endpoint.
        $this->getHeaders();
        $this->client->addHeader('host', (string) \parse_url($this->endpoint, PHP_URL_HOST));
        // A declined request must fail here instead of being served by the PHP fallback.
        $this->client->addHeader('x-appwrite-fallback', '1');
        $this->client->setEndpoint($rust);
    }

    protected function setupFunction(mixed $params): string
    {
        $function = $this->callWithAuthRetry(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], ['logging' => true, ...$params]);

        $this->assertEquals(201, $function['headers']['status-code'], 'Setup function failed with status code: ' . $function['headers']['status-code'] . ' and response: ' . json_encode($function['body'], JSON_PRETTY_PRINT));

        $functionId = $function['body']['$id'];

        return $functionId;
    }

    protected function setupDeployment(string $functionId, mixed $params): string
    {
        $deployment = $this->callWithAuthRetry(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $params);
        $this->assertEquals(202, $deployment['headers']['status-code'], 'Setup deployment failed with status code: ' . $deployment['headers']['status-code'] . ' and response: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
        $deploymentId = $deployment['body']['$id'] ?? '';

        $this->assertEventually(function () use ($functionId, $deploymentId) {
            $deployment = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertNotEquals(401, $deployment['headers']['status-code'], 'Auth failed while polling deployment status');

            $status = $deployment['body']['status'] ?? '';
            if ($status === 'failed') {
                throw new Critical('Deployment build failed: ' . ($deployment['body']['buildLogs'] ?? 'no logs'));
            }

            $this->assertEquals('ready', $status, 'Deployment status is not ready, deployment: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
        }, 120000, 500);

        // Not === so multipart/form-data works fine too
        if (($params['activate'] ?? false) == true) {
            $this->assertEventually(function () use ($functionId, $deploymentId) {
                $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ]));
                $this->assertNotEquals(401, $function['headers']['status-code'], 'Auth failed while polling function activation');

                if (
                    ($function['body']['deploymentId'] ?? '') !== $deploymentId
                    && ($function['body']['latestDeploymentId'] ?? '') === $deploymentId
                    && ($function['body']['latestDeploymentStatus'] ?? '') === 'ready'
                ) {
                    $activation = $this->updateFunctionDeployment($functionId, $deploymentId);
                    $this->assertContains(
                        $activation['headers']['status-code'],
                        [200, 409],
                        'Deployment activation request failed: ' . json_encode($activation['body'], JSON_PRETTY_PRINT)
                    );

                    if ($activation['headers']['status-code'] === 200) {
                        $function = $activation;
                    }
                }

                $this->assertEquals($deploymentId, $function['body']['deploymentId'] ?? '', 'Deployment is not activated, deployment: ' . json_encode($function['body'], JSON_PRETTY_PRINT));

                $rules = $this->client->call(Client::METHOD_GET, '/proxy/rules', [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ], [
                    'queries' => [
                        Query::equal('deploymentResourceId', [$functionId])->toString(),
                        Query::equal('trigger', ['manual'])->toString(),
                        Query::equal('type', ['deployment'])->toString(),
                        Query::equal('deploymentVcsProviderBranch', [''])->toString(),
                    ],
                ]);

                $this->assertSame(200, $rules['headers']['status-code'], 'Failed to list function domains: ' . json_encode($rules['body'], JSON_PRETTY_PRINT));
                foreach ($rules['body']['rules'] as $rule) {
                    $this->assertSame($deploymentId, $rule['deploymentId'] ?? '', 'Function domain is not activated, rule: ' . json_encode($rule, JSON_PRETTY_PRINT));
                }
            }, 120000, 500);
        }

        return $deploymentId;
    }

    protected function cleanupFunction(string $functionId): void
    {
        $maxRetries = 3;
        for ($i = 0; $i < $maxRetries; $i++) {
            $function = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));

            if ($function['headers']['status-code'] === 204) {
                return;
            }

            if ($i < $maxRetries - 1) {
                \usleep(500000);
            }
        }

        $this->assertEquals(204, $function['headers']['status-code']);
    }

    protected function createFunction(mixed $params): mixed
    {
        $function = $this->client->call(Client::METHOD_POST, '/functions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['logging' => true, ...$params]);

        return $function;
    }

    protected function updateFunction(string $functionId, mixed $params): mixed
    {
        $function = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $function;
    }

    protected function createVariable(string $functionId, mixed $params): mixed
    {
        $variable = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $variable;
    }

    protected function updateVariable(string $functionId, string $variableId, mixed $params): mixed
    {
        $variable = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId . '/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $variable;
    }

    protected function getFunction(string $functionId): mixed
    {
        $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        return $function;
    }

    protected function getDeployment(string $functionId, string $deploymentId): mixed
    {
        $deployment = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        return $deployment;
    }

    protected function getExecution(string $functionId, $executionId): mixed
    {
        $execution = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/executions/' . $executionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        return $execution;
    }

    protected function listExecutions(string $functionId, mixed $params = []): mixed
    {
        $executions = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/executions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $executions;
    }

    protected function listFunctions(mixed $params = []): mixed
    {
        $functions = $this->client->call(Client::METHOD_GET, '/functions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $functions;
    }

    protected function listDeployments(string $functionId, $params = []): mixed
    {
        $deployments = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $deployments;
    }

    protected function packageFunction(string $function): CURLFile
    {
        $folderPath = realpath(__DIR__ . '/../../../resources/functions') . "/$function";
        $tarPath = \sys_get_temp_dir() . '/appwrite-function-' . $function . '-' . \getmypid() . '-' . \uniqid('', true) . '.tar.gz';

        $tar = (new Command('tar'))
            ->option('--exclude', 'code.tar.gz')
            ->option('--exclude', 'node_modules')
            ->flag('-czf')
            ->argument($tarPath)
            ->option('-C', $folderPath)
            ->argument('.');
        Console::execute($tar, '', $this->stdout, $this->stderr);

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

    protected function createDeployment(string $functionId, mixed $params = []): mixed
    {
        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $deployment;
    }

    protected function deleteDeployment(string $functionId, string $deploymentId): mixed
    {
        $deployment = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId . '/deployments/' . $deploymentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        return $deployment;
    }

    protected function createTemplateDeployment(string $functionId, mixed $params = []): mixed
    {
        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/template', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $deployment;
    }

    protected function getTemplate(string $templateId)
    {
        $template = $this->client->call(Client::METHOD_GET, '/functions/templates/' . $templateId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        return $template;
    }

    protected function helperGetLatestCommit(string $owner, string $repository): ?string
    {
        $ch = curl_init("https://api.github.com/repos/{$owner}/{$repository}/commits/main");
        curl_setopt($ch, CURLOPT_RETURNTRANSFER, true);
        curl_setopt($ch, CURLOPT_HTTPHEADER, [
            'User-Agent: Appwrite',
            'Accept: application/vnd.github.v3+json'
        ]);

        $response = curl_exec($ch);
        $httpCode = curl_getinfo($ch, CURLINFO_HTTP_CODE);

        if ($httpCode === 200) {
            $commitData = json_decode($response, true);
            if (isset($commitData['sha'])) {
                return $commitData['sha'];
            }
        }

        return null;
    }

    protected function createExecution(string $functionId, mixed $params = []): mixed
    {
        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $execution;
    }

    protected function assertSyncExecutionStatus(string $functionId): void
    {
        // The API creates an execution even when the function returns an error.
        foreach ([499 => 'completed', 500 => 'failed'] as $code => $status) {
            $execution = $this->createExecution($functionId, [
                'async' => false,
                'path' => '/custom-response?code=' . $code . '&body=reply' . $code,
            ]);

            $this->assertSame(201, $execution['headers']['status-code']);
            $this->assertSame($status, $execution['body']['status']);
            $this->assertSame($code, $execution['body']['responseStatusCode']);
            $this->assertSame('reply' . $code, $execution['body']['responseBody']);
            $headers = \array_column($execution['body']['responseHeaders'], 'value', 'name');
            $this->assertSame($execution['body']['$id'], $headers['x-appwrite-execution-id']);
        }
    }

    /**
     * The decoded response body of an execution that completed.
     *
     * Decoding the response directly reports a failed execution as
     * `json_decode(): Argument #1 ($json) must be of type string, null given`,
     * which names neither the execution nor what went wrong with it. The
     * runtime reports both in the execution itself, so surface them.
     *
     * @return array<mixed>
     */
    protected function executionOutput(mixed $execution): array
    {
        $body = $execution['body'] ?? [];

        $this->assertContains(
            $execution['headers']['status-code'] ?? 0,
            [200, 201],
            'the execution request failed: ' . \json_encode($body)
        );

        $this->assertSame(
            'completed',
            $body['status'] ?? '',
            'execution ' . ($body['$id'] ?? '?') . ' did not complete'
                . "\n  responseStatusCode: " . ($body['responseStatusCode'] ?? '?')
                . "\n  errors: " . \trim((string) ($body['errors'] ?? ''))
                . "\n  logs: " . \trim((string) ($body['logs'] ?? ''))
        );

        $output = \json_decode((string) ($body['responseBody'] ?? ''), true);

        $this->assertIsArray(
            $output,
            'the execution completed but its body is not JSON: '
                . \var_export($body['responseBody'] ?? null, true)
        );

        return $output;
    }

    protected function deleteFunction(string $functionId): mixed
    {
        $function = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        return $function;
    }

    protected function setupFunctionDomain(string $functionId, string $subdomain = ''): string
    {
        $functionsDomain = \explode(',', System::getEnv('_APP_DOMAIN_FUNCTIONS', ''))[0];
        $subdomain = $subdomain ? $subdomain : Id::unique();
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/function', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => $subdomain . '.' . $functionsDomain,
            'functionId' => $functionId,
        ]);

        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertNotEmpty($rule['body']['$id']);
        $this->assertNotEmpty($rule['body']['domain']);

        $domain = $rule['body']['domain'];

        return $domain;
    }

    protected function getFunctionDomain(string $functionId): string
    {
        $rules = $this->client->call(Client::METHOD_GET, '/proxy/rules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('deploymentResourceId', [$functionId])->toString(),
                Query::equal('trigger', ['manual'])->toString(),
                Query::equal('type', ['deployment'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $rules['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $rules['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($rules['body']['rules']));
        $this->assertNotEmpty($rules['body']['rules'][0]['domain']);

        $domain = $rules['body']['rules'][0]['domain'];

        return $domain;
    }

    protected function getDeploymentDownload(string $functionId, string $deploymentId, string $type): mixed
    {
        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'type' => $type
        ]);

        return $response;
    }

    protected function createDuplicateDeployment(string $functionId, string $deploymentId): mixed
    {
        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/duplicate', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'deploymentId' => $deploymentId,
        ]);

        return $deployment;
    }

    protected function updateFunctionDeployment(string $functionId, string $deploymentId): mixed
    {
        $function = $this->client->call(Client::METHOD_PATCH, '/functions/' . $functionId . '/deployment', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'deploymentId' => $deploymentId
        ]);

        return $function;
    }

    protected function cancelDeployment(string $functionId, string $deploymentId): mixed
    {
        $deployment = $this->client->call(Client::METHOD_PATCH, '/functions/' . $functionId . '/deployments/' . $deploymentId . '/status', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        return $deployment;
    }

    protected function listSpecifications(array $params = []): mixed
    {
        $specifications = $this->client->call(Client::METHOD_GET, '/functions/specifications', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params);

        return $specifications;
    }

    protected function getEnabledSpecification(array $specifications): string
    {
        $specification = array_find($specifications, fn (array $specification) => $specification['enabled']);

        $this->assertNotNull($specification, 'Expected at least one enabled specification.');

        return $specification['slug'];
    }
}
