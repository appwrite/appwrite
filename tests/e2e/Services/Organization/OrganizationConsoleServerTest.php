<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Organization;

use Appwrite\Extend\Exception;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectConsole;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;
use Tests\E2E\Support\Projects\ProjectDatabase;
use Tests\E2E\Traits\WithoutHandover;
use Utopia\Database\Collection;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\System\System;

use function Swoole\Coroutine\run;

final class OrganizationConsoleServerTest extends Scope
{
    use ProjectConsole;
    use ProjectDatabase;
    use SideConsole;
    use WithoutHandover;

    private function projectReader(): Client
    {
        if (System::getEnv('_APP_RUST_MODULES', '') !== 'ready' || System::getEnv('_APP_E2E_RUST_ENDPOINT', '') === '') {
            return $this->client;
        }

        $client = $this->clientWithoutHandover();
        $client->addHeader('host', (string) \parse_url($this->endpoint, PHP_URL_HOST));

        return $client;
    }

    /**
     * A GraphQL field acts on the organization its own route names, as the same REST call does,
     * not the organization of the outer /v1/graphql request, which has none.
     */
    public function testGraphQLListsTheSameProjectsAsREST(): void
    {
        $projectId = $this->setupOrganizationProject()['projectId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders());

        $rest = $this->client->call(Client::METHOD_GET, '/organization/projects', $headers);

        $this->assertSame(200, $rest['headers']['status-code']);
        $this->assertContains($projectId, \array_column($rest['body']['projects'], '$id'));

        $graphql = $this->client->call(Client::METHOD_POST, '/graphql', $headers, [
            'query' => 'query { organizationListProjects { total projects { _id } } }',
            'variables' => [],
        ]);

        $this->assertSame(200, $graphql['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $graphql['body'], \json_encode($graphql['body']['errors'] ?? []));
        $list = $graphql['body']['data']['organizationListProjects'];
        $this->assertSame($rest['body']['total'], $list['total']);
        $this->assertEqualsCanonicalizing(
            \array_column($rest['body']['projects'], '$id'),
            \array_column($list['projects'], '_id'),
        );
    }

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
        [$version, $keys, $sequence, $encrypted] = $this->withFactory(function ($factory) use ($projectId): array {
            $platform = $factory->platform();
            $stored = $platform->getDocument('projects', $projectId);
            $raw = $platform->skipFilters(fn () => $platform->getDocument('projects', $projectId), ['encrypt']);
            $encrypted = [];
            foreach (Collection::fromDocument($platform->getCollection('projects'))->attributes() as $attribute) {
                if (\in_array('encrypt', $attribute->filters, true)) {
                    $encrypted[$attribute->key] = $raw->getAttribute($attribute->key);
                }
            }

            return [
                $stored->getAttribute('encryptionKeyVersion'),
                $platform->find('projectKeys', [Query::equal('projectInternalId', [$stored->getSequence()])]),
                $stored->getSequence(),
                $encrypted,
            ];
        });
        $this->assertSame(1, $version);
        $this->assertCount(1, $keys);
        $this->assertSame(1, $keys[0]->getAttribute('version'));
        // Every encrypted attribute with a value is stored under that key, the empty ones too. One an extending schema adds may be null
        $this->assertArrayHasKey('smtp', $encrypted);
        $this->assertArrayHasKey('oAuthProviders', $encrypted);
        foreach ($encrypted as $attribute => $value) {
            if ($value !== null || \in_array($attribute, ['smtp', 'oAuthProviders'], true)) {
                // Without the json filter a skipped read returns the stored string
                $value = \is_string($value) ? \json_decode($value, true) : $value;
                $this->assertSame($sequence . ':1', $value['key'] ?? null, $attribute);
            }
        }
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

    public function testProjectResponsesOmitTheirKeyVersions(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders());
        $project = $this->client->call(Client::METHOD_POST, '/organization/projects', $headers, [
            'projectId' => Id::unique(),
            'name' => 'Captured Project',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);
        $this->assertSame(201, $project['headers']['status-code']);
        $projectId = $project['body']['$id'];

        // A new project captures nothing; a rotation sets the version it replaces
        [$initial, $stored] = $this->withFactory(function ($factory) use ($projectId): array {
            $platform = $factory->platform();
            $initial = $platform->getDocument('projects', $projectId)->getAttribute('encryptionCapture');
            $platform->updateDocument('projects', $projectId, new Document(['encryptionCapture' => 1]));

            return [$initial, $platform->getDocument('projects', $projectId)->getAttribute('encryptionCapture')];
        });
        $this->assertNull($initial);
        $this->assertSame(1, $stored);

        // Test for SUCCESS: no response has it, even when a query selects it
        $get = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects/' . $projectId, $headers);
        $this->assertSame(200, $get['headers']['status-code']);
        $update = $this->client->call(Client::METHOD_PATCH, '/organization/projects/' . $projectId, $headers, ['name' => 'Captured Project']);
        $this->assertSame(200, $update['headers']['status-code']);
        $responses = [$project['body'], $get['body'], $update['body']];

        foreach ([[], [Query::select(['name', 'encryptionCapture', 'encryptionKeyVersion'])->toString()]] as $select) {
            $list = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', $headers, [
                'queries' => [Query::equal('$id', [$projectId])->toString(), ...$select],
            ]);
            $this->assertSame(200, $list['headers']['status-code']);
            $this->assertCount(1, $list['body']['projects']);
            $responses[] = $list['body']['projects'][0];
        }

        foreach ($responses as $response) {
            $this->assertSame($projectId, $response['$id']);
            $this->assertArrayNotHasKey('encryptionCapture', $response);
            $this->assertArrayNotHasKey('encryptionKeyVersion', $response);
        }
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects/' . Id::unique(), array_merge([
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

        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects/' . $otherProjectId, array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getOrganizationHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['projects']);

        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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
        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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

        $response = $this->projectReader()->call(Client::METHOD_GET, '/organization/projects', array_merge([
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

    private static string $ownerTeamId = '';

    private static array $claimer = [];

    private static array $members = [];

    protected function getOwnerHeaders(): array
    {
        if (self::$ownerTeamId === '') {
            $team = $this->createTeamFixture(array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
            ], $this->getConsoleHeaders()), [
                'teamId' => Id::unique(),
                'name' => 'Transfer Owner',
            ]);
            $this->assertSame(200, $team['headers']['status-code']);
            self::$ownerTeamId = $team['body']['$id'];
        }

        return array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => self::$ownerTeamId,
        ]);
    }

    /**
     * A second console user with their own organization, who has no access to the owner's.
     *
     * @return array{teamId: string, headers: array<string, string>}
     */
    protected function getClaimer(): array
    {
        if (self::$claimer === []) {
            $user = $this->getUser(true);
            $session = ['cookie' => 'a_session_console=' . $user['session']];

            $team = $this->createTeamFixture(array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
            ], $session), [
                'teamId' => Id::unique(),
                'name' => 'Transfer Claimer',
            ]);
            $this->assertSame(200, $team['headers']['status-code']);

            self::$claimer = [
                'teamId' => $team['body']['$id'],
                'headers' => array_merge($session, [
                    'x-appwrite-organization' => $team['body']['$id'],
                ]),
            ];
        }

        return self::$claimer;
    }

    /**
     * A console user with a confirmed non-owner membership of an organization.
     *
     * @param array<string, string> $ownerHeaders session headers of an owner of the organization
     * @return array<string, string> session headers of the member, scoped to that organization
     */
    protected function getMemberHeaders(string $teamId, array $ownerHeaders, string $role): array
    {
        if (isset(self::$members[$teamId . ':' . $role])) {
            return self::$members[$teamId . ':' . $role];
        }

        $email = \uniqid('transfer-' . $role . '-', true) . '@localhost.test';

        $invite = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $ownerHeaders), [
            'email' => $email,
            'name' => 'Transfer Member',
            'roles' => [$role],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $invite['headers']['status-code']);

        $tokens = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($email)['html']);

        $membership = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $tokens['membershipId'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => $tokens['userId'],
            'secret' => $tokens['secret'],
        ]);
        $this->assertSame(200, $membership['headers']['status-code']);
        $this->assertTrue($membership['body']['confirm']);
        $this->assertSame([$role], $membership['body']['roles']);

        self::$members[$teamId . ':' . $role] = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $membership['cookies']['a_session_console'],
            'x-appwrite-organization' => $teamId,
        ];

        return self::$members[$teamId . ':' . $role];
    }

    protected function createOwnerProject(?string $projectId = null, string $name = 'Transfer Project'): string
    {
        $project = $this->client->call(Client::METHOD_POST, '/organization/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()), [
            'projectId' => $projectId ?? Id::unique(),
            'name' => $name,
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);
        $this->assertSame(201, $project['headers']['status-code']);

        return $project['body']['$id'];
    }

    /**
     * Delete the project's document alone. Deleting through the API also queues the cleanup that removes
     * its transfers, so this holds the window before that cleanup runs open.
     */
    protected function deleteProjectDocument(string $projectId): void
    {
        $delete = function () use ($projectId): void {
            global $register;
            $authorization = new Authorization();
            $database = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization)->platform();

            $this->assertTrue($authorization->skip(fn () => $database->deleteDocument('projects', $projectId)));
        };

        if (Coroutine::getCid() >= 0) {
            $delete();
        } else {
            run($delete);
        }
    }

    /**
     * @param array<string, mixed> $params
     */
    protected function createTransfer(string $projectId, array $params = []): array
    {
        return $this->client->call(Client::METHOD_POST, '/organization/transfers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()), array_merge(['projectId' => $projectId], $params));
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, mixed> $params
     */
    protected function callTransfers(string $method, string $path, array $headers, array $params = []): array
    {
        return $this->client->call($method, '/organization/transfers' . $path, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $headers), $params);
    }

    public function testCreateProjectTransfer(): void
    {
        $projectId = $this->createOwnerProject();

        /**
         * Test for SUCCESS
         */
        $transfer = $this->createTransfer($projectId);

        $this->assertSame(201, $transfer['headers']['status-code']);
        $this->assertNotEmpty($transfer['body']['$id']);
        $this->assertSame('projects', $transfer['body']['resourceType']);
        $this->assertSame($projectId, $transfer['body']['resourceId']);
        $this->assertSame('Transfer Project', $transfer['body']['resourceName']);
        $this->assertSame('teams', $transfer['body']['senderType']);
        $this->assertSame(self::$ownerTeamId, $transfer['body']['senderId']);
        $this->assertSame('Transfer Owner', $transfer['body']['senderName']);
        $this->assertSame('teams', $transfer['body']['recipientType']);
        $this->assertSame('', $transfer['body']['recipientId']);
        $this->assertSame('', $transfer['body']['recipientName']);
        $this->assertSame(256, \strlen($transfer['body']['secret']));

        // Defaults to 24 hours, so it must end between 23 and 25 hours from now
        $expire = new \DateTime($transfer['body']['expire']);
        $this->assertGreaterThan(new \DateTime('+23 hours'), $expire);
        $this->assertLessThan(new \DateTime('+25 hours'), $expire);

        $restricted = $this->createTransfer($projectId, [
            'recipientId' => $this->getClaimer()['teamId'],
            'expire' => DateTime::addSeconds(new \DateTime(), 3600),
        ]);
        $this->assertSame(201, $restricted['headers']['status-code']);

        // A client clock slightly ahead of the server still gets the full 30 days
        $response = $this->createTransfer($projectId, ['expire' => DateTime::addSeconds(new \DateTime(), 30 * 24 * 60 * 60 + 60)]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($this->getClaimer()['teamId'], $restricted['body']['recipientId']);

        /**
         * Test for FAILURE
         */
        $response = $this->callTransfers(Client::METHOD_POST, '', $this->getConsoleHeaders(), ['projectId' => $projectId]);
        $this->assertSame(401, $response['headers']['status-code']);

        $response = $this->createTransfer('missing');
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::PROJECT_NOT_FOUND, $response['body']['type']);

        // The claimer's organization can't give away the owner's project
        $response = $this->callTransfers(Client::METHOD_POST, '', $this->getClaimer()['headers'], ['projectId' => $projectId]);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::PROJECT_NOT_FOUND, $response['body']['type']);

        $response = $this->createTransfer($projectId, ['recipientId' => self::$ownerTeamId]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_ALREADY_OWNED, $response['body']['type']);

        $response = $this->createTransfer($projectId, ['recipientId' => 'missing']);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TEAM_NOT_FOUND, $response['body']['type']);

        $response = $this->createTransfer($projectId, ['expire' => DateTime::addSeconds(new \DateTime(), 31 * 24 * 60 * 60)]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);

        $response = $this->createTransfer($projectId, ['expire' => DateTime::addSeconds(new \DateTime(), -60)]);
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testListProjectTransfers(): void
    {
        $projectId = $this->createOwnerProject();
        $otherProjectId = $this->createOwnerProject();
        $first = $this->createTransfer($projectId);
        $second = $this->createTransfer($projectId);
        $this->createTransfer($otherProjectId);
        $secrets = [
            $first['body']['$id'] => $first['body']['secret'],
            $second['body']['$id'] => $second['body']['secret'],
        ];

        /**
         * Test for SUCCESS
         */
        $response = $this->callTransfers(Client::METHOD_GET, '', $this->getOwnerHeaders(), ['projectId' => $projectId]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $this->assertCount(2, $response['body']['transfers']);
        foreach ($response['body']['transfers'] as $transfer) {
            $this->assertSame($projectId, $transfer['resourceId']);
            $this->assertSame('Transfer Project', $transfer['resourceName']);
            // The sender can copy the link again
            $this->assertSame($secrets[$transfer['$id']], $transfer['secret']);
        }

        $response = $this->callTransfers(Client::METHOD_GET, '', $this->getOwnerHeaders(), [
            'projectId' => $projectId,
            'queries' => [Query::limit(1)->toString(), Query::cursorAfter(new Document(['$id' => $first['body']['$id']]))->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['transfers']);
        $this->assertNotSame($first['body']['$id'], $response['body']['transfers'][0]['$id']);

        // Another organization only sees its own transfers
        $response = $this->callTransfers(Client::METHOD_GET, '', $this->getClaimer()['headers'], ['projectId' => $projectId]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['total']);

        /**
         * Test for FAILURE
         */
        $response = $this->callTransfers(Client::METHOD_GET, '', $this->getOwnerHeaders(), [
            'queries' => [Query::equal('secret', ['anything'])->toString()],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testGetProjectTransfer(): void
    {
        $projectId = $this->createOwnerProject();
        $transfer = $this->createTransfer($projectId);
        $transferId = $transfer['body']['$id'];
        $secret = $transfer['body']['secret'];

        /**
         * Test for SUCCESS
         */
        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, $this->getOwnerHeaders());
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($projectId, $response['body']['resourceId']);
        $this->assertSame($secret, $response['body']['secret']);

        // Another organization can preview the transfer with its secret, but never gets it back
        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, $this->getClaimer()['headers'], ['secret' => $secret]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Transfer Project', $response['body']['resourceName']);
        $this->assertSame('pending', $response['body']['status']);
        $this->assertSame('', $response['body']['secret']);

        /**
         * Test for FAILURE
         */
        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, $this->getClaimer()['headers']);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_NOT_FOUND, $response['body']['type']);

        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, $this->getClaimer()['headers'], ['secret' => 'wrong']);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_INVALID_SECRET, $response['body']['type']);

        $response = $this->callTransfers(Client::METHOD_GET, '/missing', $this->getOwnerHeaders());
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_NOT_FOUND, $response['body']['type']);
    }

    public function testDeleteProjectTransfer(): void
    {
        $projectId = $this->createOwnerProject();
        $transfer = $this->createTransfer($projectId);
        $transferId = $transfer['body']['$id'];

        /**
         * Test for FAILURE
         */
        $response = $this->callTransfers(Client::METHOD_DELETE, '/' . $transferId, $this->getClaimer()['headers']);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_NOT_FOUND, $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->callTransfers(Client::METHOD_DELETE, '/' . $transferId, $this->getOwnerHeaders());
        $this->assertSame(204, $response['headers']['status-code']);

        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, $this->getOwnerHeaders());
        $this->assertSame(404, $response['headers']['status-code']);

        // A deleted transfer can't be claimed
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transferId . '/status', $this->getClaimer()['headers'], [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_NOT_FOUND, $response['body']['type']);
    }

    public function testUpdateProjectTransferStatus(): void
    {
        $projectId = $this->createOwnerProject();
        $transfer = $this->createTransfer($projectId);
        $other = $this->createTransfer($projectId);
        $transferId = $transfer['body']['$id'];
        $secret = $transfer['body']['secret'];
        $claimer = $this->getClaimer();

        $key = $this->client->call(Client::METHOD_POST, '/organization/projects/' . $projectId . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Previous Owner Key',
            'scopes' => ['users.read'],
        ]);
        $this->assertSame(201, $key['headers']['status-code']);

        $users = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $key['body']['secret'],
        ]);
        $this->assertSame(200, $users['headers']['status-code']);

        // Ephemeral keys are not stored, so the claim cannot delete them
        $ephemeral = $this->client->call(Client::METHOD_POST, '/organization/projects/' . $projectId . '/keys/ephemeral', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()), [
            'scopes' => ['users.read'],
            'duration' => 3600,
        ]);
        $this->assertSame(201, $ephemeral['headers']['status-code']);

        // The project route mints them too, for a console session in admin mode
        $projectEphemeral = $this->client->call(Client::METHOD_POST, '/project/keys/ephemeral', array_merge($this->getOwnerHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ]), [
            'scopes' => ['users.read'],
            'duration' => 3600,
        ]);
        $this->assertSame(201, $projectEphemeral['headers']['status-code']);

        foreach ([$ephemeral, $projectEphemeral] as $minted) {
            $users = $this->client->call(Client::METHOD_GET, '/users', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $minted['body']['secret'],
            ]);
            $this->assertSame(200, $users['headers']['status-code']);
        }

        /**
         * Test for FAILURE
         */
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transferId . '/status', $claimer['headers'], ['secret' => 'wrong']);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_INVALID_SECRET, $response['body']['type']);

        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transferId . '/status', $this->getOwnerHeaders(), ['secret' => $secret]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_ALREADY_OWNED, $response['body']['type']);

        // The claimer's session doesn't belong to the owner's organization
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transferId . '/status', array_merge($claimer['headers'], [
            'x-appwrite-organization' => self::$ownerTeamId,
        ]), ['secret' => $secret]);
        $this->assertSame(401, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transferId . '/status', $claimer['headers'], [
            'secret' => $secret,
            'name' => 'Claimed Project',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($projectId, $response['body']['$id']);
        $this->assertSame($claimer['teamId'], $response['body']['teamId']);
        $this->assertSame('Claimed Project', $response['body']['name']);

        $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
            'x-appwrite-project' => 'console',
        ], $claimer['headers']));
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame($claimer['teamId'], $project['body']['teamId']);
        $this->assertSame('Claimed Project', $project['body']['name']);

        $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()));
        $this->assertSame(404, $project['headers']['status-code']);

        // The transfer is single use, and the previous owner's other links stop working
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transferId . '/status', $claimer['headers'], ['secret' => $secret]);
        $this->assertSame(409, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_ALREADY_ACCEPTED, $response['body']['type']);

        // Its link still answers, as accepted, and names the recipient only to its members
        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, $claimer['headers'], ['secret' => $secret]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('accepted', $response['body']['status']);
        $this->assertSame('Claimed Project', $response['body']['resourceName']);
        $this->assertSame($claimer['teamId'], $response['body']['recipientId']);
        $this->assertSame('Transfer Claimer', $response['body']['recipientName']);
        $this->assertSame('', $response['body']['secret']);

        // A member of the claiming organization sees where it went from any of their organizations
        $elsewhere = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], ['cookie' => $claimer['headers']['cookie']]), [
            'teamId' => Id::unique(),
            'name' => 'Transfer Claimer Elsewhere',
        ]);
        $this->assertSame(200, $elsewhere['headers']['status-code']);

        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, array_merge($claimer['headers'], [
            'x-appwrite-organization' => $elsewhere['body']['$id'],
        ]), ['secret' => $secret]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('accepted', $response['body']['status']);
        $this->assertSame($claimer['teamId'], $response['body']['recipientId']);
        $this->assertSame('Transfer Claimer', $response['body']['recipientName']);

        $bystander = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getConsoleHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Transfer Bystander',
        ]);
        $this->assertSame(200, $bystander['headers']['status-code']);
        $bystanderHeaders = array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => $bystander['body']['$id'],
        ]);

        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transferId, $bystanderHeaders, ['secret' => $secret]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('accepted', $response['body']['status']);
        $this->assertSame('', $response['body']['recipientId']);
        $this->assertSame('', $response['body']['recipientName']);

        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transferId . '/status', $bystanderHeaders, ['secret' => $secret]);
        $this->assertSame(409, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_ALREADY_ACCEPTED, $response['body']['type']);

        $response = $this->callTransfers(Client::METHOD_GET, '', $this->getOwnerHeaders(), ['projectId' => $projectId]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $this->assertSame($transferId, $response['body']['transfers'][0]['$id']);
        $this->assertSame('accepted', $response['body']['transfers'][0]['status']);

        $response = $this->callTransfers(Client::METHOD_GET, '/' . $other['body']['$id'], $claimer['headers'], ['secret' => $other['body']['secret']]);
        $this->assertSame(404, $response['headers']['status-code']);

        // The previous owner's keys no longer reach the project
        $users = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $key['body']['secret'],
        ]);
        $this->assertSame(401, $users['headers']['status-code']);

        foreach ([$ephemeral, $projectEphemeral] as $minted) {
            $users = $this->client->call(Client::METHOD_GET, '/users', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $minted['body']['secret'],
            ]);
            $this->assertSame(401, $users['headers']['status-code']);
        }

        $keys = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId . '/keys', array_merge([
            'x-appwrite-project' => 'console',
        ], $claimer['headers']));
        $this->assertSame(200, $keys['headers']['status-code']);
        $this->assertSame(0, $keys['body']['total']);

        // The new owner can transfer the project onwards
        $response = $this->callTransfers(Client::METHOD_POST, '', $claimer['headers'], ['projectId' => $projectId]);
        $this->assertSame(201, $response['headers']['status-code']);
    }

    public function testProjectTransferRecipient(): void
    {
        $projectId = $this->createOwnerProject();
        $claimer = $this->getClaimer();

        $third = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getConsoleHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Transfer Third',
        ]);
        $this->assertSame(200, $third['headers']['status-code']);

        $transfer = $this->createTransfer($projectId, ['recipientId' => $third['body']['$id']]);
        $this->assertSame(201, $transfer['headers']['status-code']);
        $this->assertSame('Transfer Third', $transfer['body']['recipientName']);

        // Another organization with the secret can see who may claim it, so the claim page can explain
        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transfer['body']['$id'], $claimer['headers'], ['secret' => $transfer['body']['secret']]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($third['body']['$id'], $response['body']['recipientId']);
        $this->assertSame('Transfer Third', $response['body']['recipientName']);
        $this->assertSame('Transfer Owner', $response['body']['senderName']);
        $this->assertSame('', $response['body']['secret']);

        /**
         * Test for FAILURE
         */
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transfer['body']['$id'] . '/status', $claimer['headers'], ['secret' => $transfer['body']['secret']]);
        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_RECIPIENT_MISMATCH, $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transfer['body']['$id'] . '/status', array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => $third['body']['$id'],
        ]), ['secret' => $transfer['body']['secret']]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($third['body']['$id'], $response['body']['teamId']);

        // A project moved straight to the recipient takes its pending link with it, rather than reading as claimed
        $projectId = $this->createOwnerProject();
        $transfer = $this->createTransfer($projectId, ['recipientId' => $third['body']['$id']]);
        $this->assertSame(201, $transfer['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()), [
            'teamId' => $third['body']['$id'],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($third['body']['$id'], $response['body']['teamId']);

        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transfer['body']['$id'], array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => $third['body']['$id'],
        ]), ['secret' => $transfer['body']['secret']]);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_NOT_FOUND, $response['body']['type']);
    }

    public function testProjectTransferExpired(): void
    {
        $projectId = $this->createOwnerProject();
        $transfer = $this->createTransfer($projectId, [
            'expire' => DateTime::addSeconds(new \DateTime(), 2),
        ]);
        $this->assertSame(201, $transfer['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        // Waits on the preview, since a claim before the expiration would succeed and move the project
        $this->assertEventually(function () use ($transfer) {
            $response = $this->callTransfers(Client::METHOD_GET, '/' . $transfer['body']['$id'], $this->getClaimer()['headers'], [
                'secret' => $transfer['body']['secret'],
            ]);
            $this->assertSame(410, $response['headers']['status-code']);
            $this->assertSame(Exception::TRANSFER_EXPIRED, $response['body']['type']);
        }, 10_000, 500);

        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transfer['body']['$id'] . '/status', $this->getClaimer()['headers'], [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertSame(410, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_EXPIRED, $response['body']['type']);

        $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()));
        $this->assertSame(200, $project['headers']['status-code']);

        // An expired link the project then reaches its recipient by another way stays expired, not accepted
        $recipient = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getConsoleHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Transfer Late Recipient',
        ]);
        $this->assertSame(200, $recipient['headers']['status-code']);
        $recipientHeaders = array_merge($this->getConsoleHeaders(), [
            'x-appwrite-organization' => $recipient['body']['$id'],
        ]);

        $reserved = $this->createTransfer($projectId, [
            'recipientId' => $recipient['body']['$id'],
            'expire' => DateTime::addSeconds(new \DateTime(), 2),
        ]);
        $this->assertSame(201, $reserved['headers']['status-code']);

        $this->assertEventually(function () use ($reserved, $recipientHeaders) {
            $response = $this->callTransfers(Client::METHOD_GET, '/' . $reserved['body']['$id'], $recipientHeaders, [
                'secret' => $reserved['body']['secret'],
            ]);
            $this->assertSame(410, $response['headers']['status-code']);
        }, 10_000, 500);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()), [
            'teamId' => $recipient['body']['$id'],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->callTransfers(Client::METHOD_GET, '/' . $reserved['body']['$id'], $recipientHeaders, [
            'secret' => $reserved['body']['secret'],
        ]);
        $this->assertSame(410, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_EXPIRED, $response['body']['type']);
    }

    public function testProjectTransferOfRecreatedProject(): void
    {
        $projectId = $this->createOwnerProject();
        $transfer = $this->createTransfer($projectId);
        $this->assertSame(201, $transfer['headers']['status-code']);
        $claimer = $this->getClaimer();

        $this->deleteProjectDocument($projectId);
        $this->createOwnerProject($projectId, 'Transfer Replacement');

        /**
         * Test for FAILURE
         */
        // The link moves the project it was created for, not a later one with the same ID
        $response = $this->callTransfers(Client::METHOD_GET, '/' . $transfer['body']['$id'], $claimer['headers'], [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_NOT_FOUND, $response['body']['type']);

        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transfer['body']['$id'] . '/status', $claimer['headers'], [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::TRANSFER_NOT_FOUND, $response['body']['type']);

        $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()));
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(self::$ownerTeamId, $project['body']['teamId']);
        $this->assertSame('Transfer Replacement', $project['body']['name']);
    }

    public function testProjectTransferRequiresOwner(): void
    {
        $projectId = $this->createOwnerProject();
        $transfer = $this->createTransfer($projectId);
        $this->assertSame(201, $transfer['headers']['status-code']);
        $claimer = $this->getClaimer();

        /**
         * Test for FAILURE
         */
        // Members of the sending organization hold projects.write, but only an owner may give a project away
        foreach (['developer', 'admin'] as $role) {
            $member = $this->getMemberHeaders(self::$ownerTeamId, $this->getConsoleHeaders(), $role);

            $response = $this->callTransfers(Client::METHOD_POST, '', $member, ['projectId' => $projectId]);
            $this->assertSame(401, $response['headers']['status-code'], $role);
            $this->assertSame(Exception::USER_UNAUTHORIZED, $response['body']['type']);

            $response = $this->callTransfers(Client::METHOD_DELETE, '/' . $transfer['body']['$id'], $member);
            $this->assertSame(401, $response['headers']['status-code'], $role);
            $this->assertSame(Exception::USER_UNAUTHORIZED, $response['body']['type']);

            // Nor may they read the secret back, which would let them claim it elsewhere
            $response = $this->callTransfers(Client::METHOD_GET, '', $member, ['projectId' => $projectId]);
            $this->assertSame(200, $response['headers']['status-code'], $role);
            $this->assertSame(1, $response['body']['total']);
            $this->assertSame('', $response['body']['transfers'][0]['secret']);

            $response = $this->callTransfers(Client::METHOD_GET, '/' . $transfer['body']['$id'], $member);
            $this->assertSame(200, $response['headers']['status-code'], $role);
            $this->assertSame($projectId, $response['body']['resourceId']);
            $this->assertSame('', $response['body']['secret']);
        }

        // Nor may a member of the claiming organization claim it into it
        $claimingMember = $this->getMemberHeaders($claimer['teamId'], $claimer['headers'], 'developer');
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transfer['body']['$id'] . '/status', $claimingMember, [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame(Exception::USER_UNAUTHORIZED, $response['body']['type']);

        $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectId, array_merge([
            'x-appwrite-project' => 'console',
        ], $this->getOwnerHeaders()));
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(self::$ownerTeamId, $project['body']['teamId']);

        /**
         * Test for SUCCESS
         */
        $response = $this->callTransfers(Client::METHOD_PATCH, '/' . $transfer['body']['$id'] . '/status', $claimer['headers'], [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($claimer['teamId'], $response['body']['teamId']);
    }
}
