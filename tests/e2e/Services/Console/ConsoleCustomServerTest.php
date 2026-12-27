<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Console;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Query;

final class ConsoleCustomServerTest extends Scope
{
    use ConsoleBase;
    use ProjectCustom;
    use SideServer;

    public function testGetVariables(): void
    {
        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/console/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testListOAuth2Providers(): void
    {
        // Public endpoint: must succeed without admin authentication. Drop the
        // headers from getHeaders() and only pass project + content-type.
        $response = $this->client->call(Client::METHOD_GET, '/console/oauth2-providers', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertIsArray($response['body']['oAuth2Providers']);
        $this->assertGreaterThan(0, $response['body']['total']);

        $providerIds = \array_column($response['body']['oAuth2Providers'], '$id');
        $this->assertContains('github', $providerIds);
        $this->assertNotContains('mock', $providerIds);
    }

    public function testListKeyScopes(): void
    {
        // Public endpoint: must succeed without admin authentication. Drop the
        // headers from getHeaders() and only pass project + content-type.
        $response = $this->client->call(Client::METHOD_GET, '/console/scopes/project', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertIsArray($response['body']['scopes']);
        $this->assertGreaterThan(0, $response['body']['total']);

        $scopeIds = \array_column($response['body']['scopes'], '$id');
        $this->assertContains('users.read', $scopeIds);

        $usersRead = null;
        foreach ($response['body']['scopes'] as $scope) {
            if ($scope['$id'] === 'users.read') {
                $usersRead = $scope;
                break;
            }
        }
        $this->assertNotNull($usersRead);
        $this->assertIsString($usersRead['description']);
        $this->assertNotEmpty($usersRead['description']);
        $this->assertArrayHasKey('deprecated', $usersRead);
        $this->assertIsBool($usersRead['deprecated']);
    }

    public function testListKeyScopesWithQueries(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/console/scopes/project', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['queries' => [Query::equal('deprecated', [true])->toString()]]);

        // Test for SUCCESS: only deprecated scopes
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertSame([true], \array_unique(\array_column($response['body']['scopes'], 'deprecated')));

        // Test for FAILURE: unknown attribute
        $response = $this->client->call(Client::METHOD_GET, '/console/scopes/project', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['queries' => [Query::equal('name', ['users.read'])->toString()]]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testListOrganizationScopes(): void
    {
        // Public endpoint: must succeed without admin authentication. Drop the
        // headers from getHeaders() and only pass project + content-type.
        $response = $this->client->call(Client::METHOD_GET, '/console/scopes/organization', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertIsArray($response['body']['scopes']);
        $this->assertGreaterThan(0, $response['body']['total']);

        $scopeIds = \array_column($response['body']['scopes'], '$id');
        $this->assertContains('projects.read', $scopeIds);
        $this->assertContains('organization.projects.keys.read', $scopeIds);
        $this->assertContains('organization.projects.keys.write', $scopeIds);

        $projectsRead = null;
        foreach ($response['body']['scopes'] as $scope) {
            if ($scope['$id'] === 'projects.read') {
                $projectsRead = $scope;
                break;
            }
        }
        $this->assertNotNull($projectsRead);
        $this->assertIsString($projectsRead['description']);
        $this->assertNotEmpty($projectsRead['description']);
        $this->assertArrayHasKey('deprecated', $projectsRead);
        $this->assertIsBool($projectsRead['deprecated']);
    }
}
