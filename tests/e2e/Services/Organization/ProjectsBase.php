<?php

namespace Tests\E2E\Services\Organization;

use Appwrite\Extend\Exception;
use Tests\E2E\Client;
use Tests\E2E\Services\Projects\ProjectDatabase;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\System\System;

trait ProjectsBase
{
    use ProjectDatabase;

    private static array $cachedOrganization = [];
    private static array $cachedProjectData = [];

    /**
     * Setup and cache an organization (team) for organization endpoint tests.
     */
    protected function setupOrganization(): array
    {
        if (!empty(self::$cachedOrganization)) {
            return self::$cachedOrganization;
        }

        $teamId = Id::unique();
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getConsoleHeaders()), [
            'teamId' => $teamId,
            'name' => 'Organization Test',
        ]);
        $this->assertEquals(200, $team['headers']['status-code'], 'Setup organization (team) failed');

        self::$cachedOrganization = [
            'teamId' => $team['body']['$id'] ?? $teamId,
        ];

        return self::$cachedOrganization;
    }

    /**
     * Console session headers. Admin mode is rejected for the console project.
     */
    protected function getConsoleHeaders(): array
    {
        $headers = $this->getHeaders();
        unset($headers['x-appwrite-mode']);

        return $headers;
    }

    protected function getOrganizationHeaders(): array
    {
        $organization = $this->setupOrganization();

        return array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => $organization['teamId'],
        ]);
    }

    /**
     * Setup and cache a project created via organization endpoints.
     */
    protected function setupOrganizationProject(): array
    {
        if (!empty(self::$cachedProjectData)) {
            return self::$cachedProjectData;
        }

        $project = null;
        for ($i = 0; $i < 3; $i++) {
            $project = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getOrganizationHeaders()), [
                'projectId' => Id::unique(),
                'name' => 'Organization Project Test',
                'region' => System::getEnv('_APP_REGION', 'default'),
            ]);
            if ($project['headers']['status-code'] === 201) {
                break;
            }
            \usleep(500000);
        }
        $this->assertEquals(201, $project['headers']['status-code'], 'Setup organization project failed');

        self::$cachedProjectData = [
            'projectId' => $project['body']['$id'],
            'teamId' => $this->setupOrganization()['teamId'],
        ];

        return self::$cachedProjectData;
    }

    public function testCreateProject(): void
    {
        $organization = $this->setupOrganization();
        $teamId = $organization['teamId'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Organization Project Test',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Organization Project Test', $response['body']['name']);
        $this->assertEquals($teamId, $response['body']['teamId']);
        $this->assertEquals(PROJECT_STATUS_ACTIVE, $response['body']['status']);

        // POST /v1/organization/projects writes the project with key version 1 and that key
        $projectId = $response['body']['$id'];
        [$version, $keys] = $this->withFactory(function ($factory) use ($projectId): array {
            $platform = $factory->platform();
            $stored = $platform->getDocument('projects', $projectId);

            return [
                $stored->getAttribute('encryptionKeyVersion'),
                $platform->find('projectKeys', [Query::equal('projectInternalId', [$stored->getSequence()])]),
            ];
        });
        $this->assertSame(1, $version);
        $this->assertCount(1, $keys);
        $this->assertSame(1, $keys[0]->getAttribute('version'));
        $this->assertSame($projectId, $keys[0]->getAttribute('projectId'));

        /**
         * Test for FAILURE - missing organization header
         */
        $response = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getConsoleHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Organization Project Test',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for FAILURE - empty name
         */
        $response = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'projectId' => Id::unique(),
            'name' => '',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateDuplicateProject(): void
    {
        $organization = $this->setupOrganization();
        $projectId = Id::unique();

        $response = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'projectId' => $projectId,
            'name' => 'Original Organization Project',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Test for FAILURE - duplicate project ID
         */
        $response = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'projectId' => $projectId,
            'name' => 'Duplicate Organization Project',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals(409, $response['body']['code']);
        $this->assertEquals(Exception::PROJECT_ALREADY_EXISTS, $response['body']['type']);
    }

    public function testGetProject(): void
    {
        $data = $this->setupOrganizationProject();
        $projectId = $data['projectId'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($projectId, $response['body']['$id']);
        $this->assertEquals('Organization Project Test', $response['body']['name']);
        $this->assertEquals(PROJECT_STATUS_ACTIVE, $response['body']['status']);

        /**
         * Test for FAILURE - project not found
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects/' . Id::unique(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);

        /**
         * Test for FAILURE - project from different organization
         */
        $otherTeam = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getConsoleHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Other Organization',
        ]);
        $this->assertContains($otherTeam['headers']['status-code'], [200]);
        $otherTeamId = $otherTeam['body']['$id'] ?? $otherTeam['body']['teamId'];

        $otherProject = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => $otherTeamId,
        ])), [
            'projectId' => Id::unique(),
            'name' => 'Other Organization Project',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);
        $this->assertEquals(201, $otherProject['headers']['status-code']);
        $otherProjectId = $otherProject['body']['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $otherProjectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateProject(): void
    {
        $data = $this->setupOrganizationProject();
        $projectId = $data['projectId'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/organization/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'name' => 'Updated Organization Project',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($projectId, $response['body']['$id']);
        $this->assertEquals('Updated Organization Project', $response['body']['name']);

        /**
         * Test for FAILURE - project not found
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/organization/projects/' . Id::unique(), array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'name' => 'Should Fail',
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);

        /**
         * Test for FAILURE - empty name
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/organization/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'name' => '',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testDeleteProject(): void
    {
        $organization = $this->setupOrganization();

        $project = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project To Delete',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $projectId = $project['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/organization/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        // Verify project is actually deleted
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);

        /**
         * Test for FAILURE - project not found (already deleted)
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/organization/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testListProjects(): void
    {
        $organization = $this->setupOrganization();
        $teamId = $organization['teamId'];

        // Create a second project in the same organization
        $project2 = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Second Organization Project',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $project2['headers']['status-code']);
        $project2Id = $project2['body']['$id'];

        /**
         * Test for SUCCESS - basic list
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));
        $this->assertGreaterThan(0, $response['body']['total']);

        /**
         * Test search queries
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders(), [
            'search' => 'Second Organization Project',
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertIsArray($response['body']['projects']);
        $this->assertContains('Second Organization Project', \array_column($response['body']['projects'], 'name'));

        /**
         * Test pagination with limit
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['projects']);

        /**
         * Test pagination with offset
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'queries' => [
                Query::offset(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test query by name
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'queries' => [
                Query::equal('name', ['Second Organization Project'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, count($response['body']['projects']));
        $this->assertContains('Second Organization Project', \array_column($response['body']['projects'], 'name'));

        /**
         * Test cursor pagination
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['projects']);

        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $response['body']['projects'][0]['$id']]))->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE - invalid cursor
         */
        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testListProjectsQuerySelect(): void
    {
        $name = 'Select Organization Project ' . Id::unique();

        $project = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'projectId' => Id::unique(),
            'name' => $name,
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $projectId = $project['body']['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()), [
            'queries' => [
                Query::equal('$id', [$projectId])->toString(),
                Query::select(['name'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['projects']);
        $this->assertSame($projectId, $response['body']['projects'][0]['$id']);
        $this->assertSame($name, $response['body']['projects'][0]['name']);
        $this->assertArrayNotHasKey('teamId', $response['body']['projects'][0]);
    }
}
