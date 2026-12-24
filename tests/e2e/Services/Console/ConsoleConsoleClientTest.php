<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Console;

use Appwrite\Extend\Exception;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model\ConsoleVariables;
use Swoole\Http\Response as SwooleResponse;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectConsole;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\System\System;

final class ConsoleConsoleClientTest extends Scope
{
    use ConsoleBase;
    use ProjectConsole;
    use SideClient;

    public function testGetVariables(): void
    {
        /**
         * Test for SUCCESS
         */
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $headers = $this->consoleReadHeaders($headers);
        $response = $this->client->call(Client::METHOD_GET, '/console/variables', $headers);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsString($response['body']['_APP_DOMAIN_TARGET_CNAME']);
        $this->assertIsString($response['body']['_APP_DOMAIN_TARGET_A']);
        $this->assertIsInt($response['body']['_APP_COMPUTE_BUILD_TIMEOUT']);
        $this->assertIsString($response['body']['_APP_DOMAIN_TARGET_AAAA']);
        $this->assertSame('0 issue "digicert.com"', $response['body']['_APP_DOMAIN_TARGET_CAA']);
        $this->assertIsInt($response['body']['_APP_STORAGE_LIMIT']);
        $this->assertIsInt($response['body']['_APP_COMPUTE_SIZE_LIMIT']);
        $this->assertIsBool($response['body']['_APP_DOMAIN_ENABLED']);
        $this->assertIsBool($response['body']['_APP_VCS_ENABLED']);
        $this->assertIsBool($response['body']['_APP_REVIEWS_ENABLED']);
        $this->assertIsString($response['body']['_APP_DOMAIN_SITES']);
        $this->assertIsString($response['body']['_APP_DOMAIN_FUNCTIONS']);
        $this->assertIsString($response['body']['_APP_OPTIONS_FORCE_HTTPS']);
        $this->assertIsString($response['body']['_APP_DOMAINS_NAMESERVERS']);
        $this->assertIsString($response['body']['_APP_DB_ADAPTER']);
        $body = $response['body'];
        $model = Response::hasModel(Response::MODEL_CONSOLE_VARIABLES)
            ? (new Response(new SwooleResponse()))->getModel(Response::MODEL_CONSOLE_VARIABLES)
            : new ConsoleVariables();
        $this->assertSame(\array_keys($model->getRules()), \array_keys($body));
        $this->assertIsString($body['_APP_USAGE_STATS']);
        $this->assertIsInt($body['maxIndexLength']);
        foreach ($body as $name => $value) {
            if (\str_starts_with($name, 'supportFor')) {
                $this->assertIsBool($value, $name);
            }
        }

        $providers = $body['_APP_VCS_PROVIDERS'];
        $this->assertIsList($providers);
        $expected = [];
        foreach (Config::getParam('vcs') as $provider => $definition) {
            foreach ($definition['variables'] ?? [] as $variable) {
                if (($variable['required'] ?? false) && empty(System::getEnv($variable['envVariable'], ''))) {
                    continue 2;
                }
            }
            $expected[] = $provider;
        }
        $this->assertSame($expected, $providers);
        $this->assertSame(System::getEnv('_APP_REVIEWS_SECRET', '') !== '', $body['_APP_REVIEWS_ENABLED']);
        $this->assertSame($providers !== [], $body['_APP_VCS_ENABLED']);
        foreach (['_APP_VCS_PROVIDERS_WITH_REPOSITORY_CREATION', '_APP_VCS_PROVIDERS_WITH_PUBLIC_REPOSITORIES'] as $name) {
            $subset = $body[$name];
            $this->assertIsList($subset);
            $this->assertSame(\array_values(\array_intersect($providers, $subset)), $subset);
        }
    }

    public function testGetVariablesSpatialSupport(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $headers = $this->consoleReadHeaders($headers);
        $response = $this->client->call(Client::METHOD_GET, '/console/variables', $headers);

        $this->assertSame(200, $response['headers']['status-code']);

        $adapter = $response['body']['_APP_DB_ADAPTER'];
        $this->assertSame(
            \in_array($adapter, ['mariadb', 'mysql', 'postgresql'], true),
            $response['body']['supportForSpatials'],
            'Spatial support is advertised exactly on the SQL adapters (adapter: ' . $adapter . ')',
        );
    }

    public function testListOAuth2Providers(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $headers = $this->consoleReadHeaders($headers);
        $response = $this->client->call(Client::METHOD_GET, '/console/oauth2-providers', $headers);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertIsArray($response['body']['oAuth2Providers']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertCount($response['body']['total'], $response['body']['oAuth2Providers']);

        $providerIds = \array_column($response['body']['oAuth2Providers'], '$id');
        $this->assertEquals('amazon', $providerIds[0]);
        $this->assertEquals('zoom', $providerIds[\count($providerIds) - 1]);

        // Well-known providers must be present
        $this->assertContains('github', $providerIds);
        $this->assertContains('google', $providerIds);

        // Mock providers must be excluded
        $this->assertNotContains('mock', $providerIds);
        $this->assertNotContains('mock-unverified', $providerIds);

        // Every provider has the expected shape
        foreach ($response['body']['oAuth2Providers'] as $provider) {
            $this->assertArrayHasKey('$id', $provider);
            $this->assertIsString($provider['$id']);
            $this->assertArrayHasKey('parameters', $provider);
            $this->assertIsArray($provider['parameters']);
            $this->assertGreaterThan(0, \count($provider['parameters']));

            foreach ($provider['parameters'] as $parameter) {
                $this->assertArrayHasKey('$id', $parameter);
                $this->assertIsString($parameter['$id']);
                $this->assertNotEmpty($parameter['$id']);
                $this->assertArrayHasKey('name', $parameter);
                $this->assertIsString($parameter['name']);
                $this->assertNotEmpty($parameter['name']);
                $this->assertArrayHasKey('example', $parameter);
                $this->assertIsString($parameter['example']);
                $this->assertArrayHasKey('hint', $parameter);
                $this->assertIsString($parameter['hint']);
                $this->assertContains($parameter['type'], ['string', 'integer', 'boolean', 'array']);
                $this->assertIsArray($parameter['values']);
                $this->assertIsInt($parameter['max']);
            }
        }

        $parameters = [];
        foreach ($response['body']['oAuth2Providers'] as $provider) {
            $parameters[$provider['$id']] = \array_column($provider['parameters'], null, '$id');
        }
        $this->assertEquals('array', $parameters['microsoft']['prompt']['type']);
        $this->assertEquals(['none', 'login', 'consent', 'select_account'], $parameters['microsoft']['prompt']['values']);
        $this->assertSame(1, $parameters['microsoft']['prompt']['max']);
        $this->assertSame(1, $parameters['discord']['prompt']['max']);
        $this->assertSame(3, $parameters['google']['prompt']['max']);
        $this->assertSame(20, $parameters['google']['nativeClientIds']['max']);
        $this->assertSame(20, $parameters['apple']['nativeClientIds']['max']);
        $this->assertSame(0, $parameters['microsoft']['tenant']['max']);
        $this->assertEquals('integer', $parameters['oidc']['maxAge']['type']);
        $this->assertEquals('array', $parameters['google']['nativeClientIds']['type']);
        $this->assertEquals([], $parameters['google']['nativeClientIds']['values']);
        $this->assertEquals('string', $parameters['microsoft']['tenant']['type']);

        // GitHub provider has the expected metadata for clientId, including the hint
        $github = null;
        foreach ($response['body']['oAuth2Providers'] as $provider) {
            if ($provider['$id'] === 'github') {
                $github = $provider;
                break;
            }
        }
        $this->assertNotNull($github);
        $this->assertCount(3, $github['parameters']);
        $clientId = $github['parameters'][0];
        $this->assertEquals('clientId', $clientId['$id']);
        $this->assertEquals('OAuth2 app Client ID, or App ID', $clientId['name']);
        $this->assertEquals('e4d87900000000540733', $clientId['example']);
        $this->assertEquals('Example of wrong value: 370006', $clientId['hint']);
        $clientSecret = $github['parameters'][1];
        $this->assertEquals('clientSecret', $clientSecret['$id']);
        $this->assertEquals('Client Secret', $clientSecret['name']);
        $this->assertNotEmpty($clientSecret['example']);
        $this->assertEquals('', $clientSecret['hint']);
        $prompt = $github['parameters'][2];
        $this->assertEquals('prompt', $prompt['$id']);
        $this->assertEquals('Prompt', $prompt['name']);
        $this->assertEquals('["select_account"]', $prompt['example']);

        // Multi-parameter provider (Apple) exposes its non-clientSecret fields
        $apple = null;
        foreach ($response['body']['oAuth2Providers'] as $provider) {
            if ($provider['$id'] === 'apple') {
                $apple = $provider;
                break;
            }
        }
        $this->assertNotNull($apple);
        $appleParamIds = \array_column($apple['parameters'], '$id');
        $this->assertContains('serviceId', $appleParamIds);
        $this->assertContains('keyId', $appleParamIds);
        $this->assertContains('teamId', $appleParamIds);
        $this->assertContains('p8File', $appleParamIds);
        // Apple does not expose a single clientSecret param
        $this->assertNotContains('clientSecret', $appleParamIds);

        // Sandbox providers (e.g. paypalSandbox) are included
        $this->assertContains('paypalSandbox', $providerIds);
    }

    public function testListOAuth2ProvidersWithQueries(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $headers = $this->consoleReadHeaders($headers);

        /**
         * Test for SUCCESS
         */
        $all = $this->client->call(Client::METHOD_GET, '/console/oauth2-providers', $headers);
        $this->assertSame(200, $all['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/console/oauth2-providers', $headers, [
            'queries' => [Query::equal('$id', ['github', 'google'])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $this->assertSame(['github', 'google'], \array_column($response['body']['oAuth2Providers'], '$id'));
        $this->assertNotEmpty($response['body']['oAuth2Providers'][0]['parameters']);

        $response = $this->client->call(Client::METHOD_GET, '/console/oauth2-providers', $headers, [
            'queries' => [Query::limit(2)->toString(), Query::offset(1)->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($all['body']['total'], $response['body']['total']);
        $this->assertSame(
            \array_slice(\array_column($all['body']['oAuth2Providers'], '$id'), 1, 2),
            \array_column($response['body']['oAuth2Providers'], '$id'),
        );

        $response = $this->client->call(Client::METHOD_GET, '/console/oauth2-providers', $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => 'amazon']))->toString(), Query::limit(1)->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($all['body']['oAuth2Providers'][1]['$id'], $response['body']['oAuth2Providers'][0]['$id']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/console/oauth2-providers', $headers, [
            'queries' => [Query::equal('parameters', ['clientId'])->toString()],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testListKeyScopes(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/console/scopes/project', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertIsArray($response['body']['scopes']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertCount($response['body']['total'], $response['body']['scopes']);

        $scopeIds = \array_column($response['body']['scopes'], '$id');

        // Well-known scopes must be present
        $this->assertContains('users.read', $scopeIds);
        $this->assertContains('users.write', $scopeIds);
        $this->assertContains('functions.read', $scopeIds);
        $this->assertContains('functions.write', $scopeIds);

        // Every scope has the expected shape
        foreach ($response['body']['scopes'] as $scope) {
            $this->assertArrayHasKey('$id', $scope);
            $this->assertIsString($scope['$id']);
            $this->assertNotEmpty($scope['$id']);
            $this->assertArrayHasKey('description', $scope);
            $this->assertIsString($scope['description']);
            $this->assertNotEmpty($scope['description']);
            $this->assertArrayHasKey('deprecated', $scope);
            $this->assertIsBool($scope['deprecated']);
        }

        // A specific scope has the expected description
        $usersRead = null;
        foreach ($response['body']['scopes'] as $scope) {
            if ($scope['$id'] === 'users.read') {
                $usersRead = $scope;
                break;
            }
        }
        $this->assertNotNull($usersRead);
        $this->assertEquals('Access to read users', $usersRead['description']);
    }

    public function testListOrganizationScopes(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/console/scopes/organization', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertIsArray($response['body']['scopes']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertCount($response['body']['total'], $response['body']['scopes']);

        $scopeIds = \array_column($response['body']['scopes'], '$id');

        // Well-known scopes must be present
        $this->assertContains('projects.read', $scopeIds);
        $this->assertContains('projects.write', $scopeIds);
        $this->assertContains('organization.projects.keys.read', $scopeIds);
        $this->assertContains('organization.projects.keys.write', $scopeIds);

        // Every scope has the expected shape
        foreach ($response['body']['scopes'] as $scope) {
            $this->assertArrayHasKey('$id', $scope);
            $this->assertIsString($scope['$id']);
            $this->assertNotEmpty($scope['$id']);
            $this->assertArrayHasKey('description', $scope);
            $this->assertIsString($scope['description']);
            $this->assertNotEmpty($scope['description']);
            $this->assertArrayHasKey('deprecated', $scope);
            $this->assertIsBool($scope['deprecated']);
            $this->assertArrayHasKey('category', $scope);
            $this->assertIsString($scope['category']);
        }

        // A specific scope has the expected description
        $projectsRead = null;
        foreach ($response['body']['scopes'] as $scope) {
            if ($scope['$id'] === 'projects.read') {
                $projectsRead = $scope;
                break;
            }
        }
        $this->assertNotNull($projectsRead);
        $this->assertEquals('Access to read organization projects', $projectsRead['description']);
    }

    public function testListTotal(): void
    {
        $lists = [
            '/console/oauth2-providers' => 'oAuth2Providers',
            '/console/scopes/project' => 'scopes',
            '/console/scopes/organization' => 'scopes',
        ];

        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        foreach ($lists as $path => $key) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, ['total' => true]);
            $this->assertEquals(200, $response['headers']['status-code'], $path);
            $this->assertGreaterThan(0, $response['body']['total'], $path);
            $this->assertCount($response['body']['total'], $response['body'][$key], $path);

            $response = $this->client->call(Client::METHOD_GET, $path, $headers, ['total' => false]);
            $this->assertEquals(200, $response['headers']['status-code'], $path);
            $this->assertEquals(0, $response['body']['total'], $path);
            $this->assertNotEmpty($response['body'][$key], $path);
        }
    }

    public function testConsoleWithAdminMode(): void
    {
        $this->markTestSkipped();

        /**
         * Test for SUCCESS
         */
        /*
         $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
             'content-type' => 'application/json',
             'x-appwrite-project' => $this->getProject()['$id'],
             'x-appwrite-mode' => 'admin',
         ], $this->getHeaders()));

         $this->assertEquals(400, $response['headers']['status-code']);
         $this->assertEquals(Exception::GENERAL_BAD_REQUEST, $response['body']['type']);
         */
    }
}
