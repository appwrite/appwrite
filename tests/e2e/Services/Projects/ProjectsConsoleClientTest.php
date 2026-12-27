<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Projects;

use Appwrite\Extend\Exception;
use Appwrite\Tests\Async;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectConsole;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Support\Projects\ProjectDatabase;
use Tests\E2E\Traits\WithoutHandover;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

final class ProjectsConsoleClientTest extends Scope
{
    use ProjectsBase;
    use ProjectConsole;
    use ProjectDatabase;
    use SideClient;
    use Async;
    use WithoutHandover;

    #[Group('smtpAndTemplates')]
    #[Group('projectsCRUD')]
    public function testCreateProject(): void
    {
        /**
         * Test for SUCCESS
         */
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Project Test',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertEquals('Project Test', $team['body']['name']);
        $this->assertNotEmpty($team['body']['$id']);

        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4'
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Project Test', $response['body']['name']);
        $this->assertEquals($team['body']['$id'], $response['body']['teamId']);
        $this->assertEquals(PROJECT_STATUS_ACTIVE, $response['body']['status']);
        $this->assertArrayHasKey('platforms', $response['body']);
        $this->assertArrayHasKey('webhooks', $response['body']);
        $this->assertArrayHasKey('keys', $response['body']);
        $this->assertEquals(false, $response['body']['authDisposableEmails']);
        $this->assertEquals(false, $response['body']['authCanonicalEmails']);
        $this->assertEquals(false, $response['body']['authFreeEmails']);

        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $team['body']['$id'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Project Test', $response['body']['name']);
        $this->assertEquals($team['body']['$id'], $response['body']['teamId']);
        $this->assertEquals(PROJECT_STATUS_ACTIVE, $response['body']['status']);
        $this->assertArrayHasKey('platforms', $response['body']);
        $this->assertArrayHasKey('webhooks', $response['body']);
        $this->assertArrayHasKey('keys', $response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => '',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testDeleteProjectWithMultiDB(): void
    {
        // Create a team and project
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'MultiDB Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'MultiDB Project',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $projectId = $project['body']['$id'];

        $projectAdminHeaders = array_merge($this->getHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ]);

        // Create legacy database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', $projectAdminHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'Legacy DB',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', $projectAdminHeaders, [
            'collectionId' => Id::unique(),
            'name' => 'Legacy Collection',
            'documentSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);

        // Create documentsdb database and collection
        $documentsDb = $this->client->call(Client::METHOD_POST, '/documentsdb', $projectAdminHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'Documents DB',
        ]);
        $this->assertEquals(201, $documentsDb['headers']['status-code']);
        $documentsDbId = $documentsDb['body']['$id'];

        $documentsCollection = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $documentsDbId . '/collections', $projectAdminHeaders, [
            'collectionId' => Id::unique(),
            'name' => 'Documents Collection',
            'documentSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $documentsCollection['headers']['status-code']);

        // Create vectorsdb database and collection
        $vectorDb = $this->client->call(Client::METHOD_POST, '/vectorsdb', $projectAdminHeaders, [
            'databaseId' => Id::unique(),
            'name' => 'Vector DB',
        ]);
        $this->assertEquals(201, $vectorDb['headers']['status-code']);
        $vectorDbId = $vectorDb['body']['$id'];

        $vectorCollection = $this->client->call(Client::METHOD_POST, '/vectorsdb/' . $vectorDbId . '/collections', $projectAdminHeaders, [
            'collectionId' => Id::unique(),
            'name' => 'Vector Collection',
            'dimension' => 3,
            'documentSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $vectorCollection['headers']['status-code']);

        // Keep the database locations before the project and its catalog disappear.
        $collections = [
            $databaseId => $collection['body']['$id'],
            $documentsDbId => $documentsCollection['body']['$id'],
            $vectorDbId => $vectorCollection['body']['$id'],
        ];
        [$deleted, $tables] = $this->withFactory(function ($factory) use ($projectId, $collections): array {
            $project = $factory->platform()->getDocument('projects', $projectId);
            $dbForProject = $factory->project($project);
            $tables = [];
            foreach ($collections as $id => $collectionId) {
                $database = $dbForProject->getDocument('databases', $id);
                $catalog = 'database_' . $database->getSequence();
                $table = $catalog . '_collection_' . $dbForProject->getDocument($catalog, $collectionId)->getSequence();
                $this->assertTrue($factory->tenant($database, $project)->collectionExists($table));
                $tables[$table] = $database;
            }
            return [$project, $tables];
        });

        // Delete project
        $delete = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $delete['headers']['status-code']);

        // Ensure project is gone
        $getProject = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(404, $getProject['headers']['status-code']);

        $this->assertEventually(function () use ($deleted, $tables): void {
            $this->withFactory(function ($factory) use ($deleted, $tables): void {
                foreach ($tables as $table => $database) {
                    $connection = $factory->tenant($database, $deleted);
                    $this->assertFalse($connection->collectionExists($table), $table);
                    $this->assertSame($connection->hasSharedTables(), $connection->collectionExists(Database::METADATA), $table);
                }
            });
        }, 30_000, 500);
    }

    public function testCreateDuplicateProject(): void
    {
        // Create a team
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Duplicate Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // Create a project
        $projectId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => $projectId,
            'name' => 'Original Project',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => $projectId,
            'name' => 'Project Duplicate',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals(409, $response['body']['code']);
        $this->assertEquals(Exception::PROJECT_ALREADY_EXISTS, $response['body']['type']);
    }

    #[Group('projectsCRUD')]
    public function testTransferProjectTeam()
    {
        /**
         * Test for SUCCESS
         */
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Team 1',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertEquals('Team 1', $team['body']['name']);
        $this->assertNotEmpty($team['body']['$id']);

        $team1 = $team['body']['$id'];

        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Team 2',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertEquals('Team 2', $team['body']['name']);
        $this->assertNotEmpty($team['body']['$id']);

        $team2 = $team['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Team 1 Project',
            'teamId' => $team1,
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Team 1 Project', $response['body']['name']);
        $this->assertEquals($team1, $response['body']['teamId']);
        $this->assertArrayHasKey('platforms', $response['body']);
        $this->assertArrayHasKey('webhooks', $response['body']);
        $this->assertArrayHasKey('keys', $response['body']);

        $projectId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'teamId' => $team2,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Team 1 Project', $response['body']['name']);
        $this->assertEquals($team2, $response['body']['teamId']);

        $victimProjectId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => $victimProjectId,
            'name' => 'Victim Project',
            'teamId' => $team1,
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $victimProjectId . '/team', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'teamId' => $team2,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals(Exception::USER_UNAUTHORIZED, $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '//projects/anything/team', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'teamId' => $team2,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals(Exception::USER_UNAUTHORIZED, $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/0/team', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'teamId' => $team2,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals(Exception::USER_UNAUTHORIZED, $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $victimProjectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($team1, $response['body']['teamId']);
    }

    #[Group('projectsCRUD')]
    public function testTransferProjectTeamRequiresOwnership(): void
    {
        $sourceTeamId = Id::unique();
        $projectId = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Transfer Source Project',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ], $sourceTeamId);

        $foreignTeam = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Foreign Team',
        ]);
        $this->assertSame(200, $foreignTeam['headers']['status-code']);
        $foreignTeamId = $foreignTeam['body']['$id'];

        $email = 'transfer-' . Id::unique() . '@localhost.test';
        ['membershipId' => $membershipId] = $this->setupUserMembership([
            'teamId' => $sourceTeamId,
            'email' => $email,
            'name' => 'Transfer User',
            'roles' => ['owner'],
        ]);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session['cookies']['a_session_' . $this->getProject()['$id']],
        ];

        $ownTeam = $this->createTeamFixture($headers, [
            'teamId' => Id::unique(),
            'name' => 'Own Team',
        ]);
        $this->assertSame(200, $ownTeam['headers']['status-code']);
        $ownTeamId = $ownTeam['body']['$id'];

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', $headers, [
            'teamId' => $foreignTeamId,
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame(Exception::USER_UNAUTHORIZED, $response['body']['type']);

        foreach ([['developer'], ['project-' . $projectId . '-developer'], ['project-' . $projectId . '-owner']] as $roles) {
            $this->updateMembershipRole($sourceTeamId, $membershipId, $roles);

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', $headers, [
                'teamId' => $ownTeamId,
            ]);
            $this->assertSame(401, $response['headers']['status-code'], 'Roles: ' . \implode(',', $roles));
            $this->assertSame(Exception::USER_UNAUTHORIZED, $response['body']['type']);
        }

        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame($sourceTeamId, $project['body']['teamId']);

        /**
         * Test for SUCCESS
         */
        $this->updateMembershipRole($sourceTeamId, $membershipId, ['owner']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', $headers, [
            'teamId' => $ownTeamId,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($ownTeamId, $response['body']['teamId']);
    }

    #[Group('projectsCRUD')]
    public function testListProject(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        $client = System::getEnv('_APP_RUST_MODULES', '') === 'ready' ? $this->clientWithoutHandover() : $this->client;
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], $this->getHeaders());
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '' && System::getEnv('_APP_RUST_MODULES', '') === 'ready') {
            $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
        }
        $page = $client->call(Client::METHOD_GET, '/projects', $headers, [
            'queries' => [Query::equal('$id', [$id])->toString(), Query::select(['name'])->toString()],
            'total' => 'false',
        ]);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame(0, $page['body']['total']);
        $this->assertSame([$id], array_column($page['body']['projects'], '$id'));
        $this->assertArrayNotHasKey('teamId', $page['body']['projects'][0]);
        $missing = $client->call(Client::METHOD_GET, '/projects', $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => Id::unique()]))->toString()],
        ]);
        $this->assertSame(400, $missing['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $missing['body']['type']);

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        /**
         * Test search queries
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders(), [
            'search' => $id
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertIsArray($response['body']['projects']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders(), [
            'search' => 'Project Test'
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertIsArray($response['body']['projects']);

        /**
         * Test pagination
         */
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Project Test 2',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertEquals('Project Test 2', $team['body']['name']);
        $this->assertNotEmpty($team['body']['$id']);

        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test 2',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Project Test 2', $response['body']['name']);
        $this->assertEquals($team['body']['$id'], $response['body']['teamId']);
        $this->assertArrayHasKey('platforms', $response['body']);
        $this->assertArrayHasKey('webhooks', $response['body']);
        $this->assertArrayHasKey('keys', $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('teamId', [$team['body']['$id']])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertCount(1, $response['body']['projects']);
        $this->assertEquals($team['body']['$id'], $response['body']['projects'][0]['teamId']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertCount(1, $response['body']['projects']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::offset(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('name', ['Project Test 2'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThanOrEqual(1, count($response['body']['projects']));
        $this->assertEquals('Project Test 2', $response['body']['projects'][0]['name']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::orderDesc()->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $response['body']['projects'][0]['$id']]))->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    #[Group('projectsCRUD')]
    public function testListProjectsQuerySelect(): void
    {
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Query Select Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Query Select Test Project',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $projectId = $project['body']['$id'];

        /**
         * Test Query.select - basic fields
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['$id', 'name'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        $project = $response['body']['projects'][0];
        $this->assertArrayHasKey('$id', $project);
        $this->assertArrayHasKey('name', $project);
        $this->assertArrayNotHasKey('platforms', $project);
        $this->assertArrayNotHasKey('webhooks', $project);
        $this->assertArrayNotHasKey('keys', $project);
        $this->assertArrayNotHasKey('oAuthProviders', $project);
        $this->assertArrayNotHasKey('smtpEnabled', $project);
        $this->assertArrayNotHasKey('smtpHost', $project);
        $this->assertArrayNotHasKey('authLimit', $project);
        $this->assertArrayNotHasKey('authDuration', $project);

        /**
         * Test Query.select - multiple fields
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4'
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['$id', 'name', 'teamId', 'description', '$createdAt', '$updatedAt'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        $project = $response['body']['projects'][0];
        $this->assertArrayHasKey('$id', $project);
        $this->assertArrayHasKey('name', $project);
        $this->assertArrayHasKey('teamId', $project);
        $this->assertArrayHasKey('description', $project);
        $this->assertArrayHasKey('$createdAt', $project);
        $this->assertArrayHasKey('$updatedAt', $project);
        $this->assertArrayNotHasKey('platforms', $project);
        $this->assertArrayNotHasKey('webhooks', $project);
        $this->assertArrayNotHasKey('keys', $project);
        $this->assertArrayNotHasKey('oAuthProviders', $project);
        $this->assertArrayNotHasKey('smtpEnabled', $project);
        $this->assertArrayNotHasKey('authLimit', $project);

        /**
         * Test Query.select combined with filters
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['$id', 'name', 'teamId'])->toString(),
                Query::equal('name', ['Query Select Test Project'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertCount(1, $response['body']['projects']);

        $project = $response['body']['projects'][0];
        $this->assertArrayHasKey('$id', $project);
        $this->assertArrayHasKey('name', $project);
        $this->assertArrayHasKey('teamId', $project);
        $this->assertEquals('Query Select Test Project', $project['name']);
        $this->assertEquals($teamId, $project['teamId']);
        $this->assertArrayNotHasKey('platforms', $project);
        $this->assertArrayNotHasKey('webhooks', $project);
        $this->assertArrayNotHasKey('keys', $project);
        $this->assertArrayNotHasKey('oAuthProviders', $project);
        $this->assertArrayNotHasKey('smtpEnabled', $project);
        $this->assertArrayNotHasKey('authLimit', $project);

        /**
         * Test Query.select combined with limit
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['$id', 'name'])->toString(),
                Query::limit(2)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertLessThanOrEqual(2, count($response['body']['projects']));

        foreach ($response['body']['projects'] as $p) {
            $this->assertArrayHasKey('$id', $p);
            $this->assertArrayHasKey('name', $p);
            $this->assertArrayNotHasKey('platforms', $p);
            $this->assertArrayNotHasKey('webhooks', $p);
            $this->assertArrayNotHasKey('keys', $p);
            $this->assertArrayNotHasKey('oAuthProviders', $p);
            $this->assertArrayNotHasKey('smtpEnabled', $p);
            $this->assertArrayNotHasKey('authLimit', $p);
        }

        /**
         * Test Query.select with subquery attributes (platforms, webhooks, etc.)
         * When explicitly selected, subqueries should still run
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['$id', 'name', 'platforms'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        $project = $response['body']['projects'][0];
        $this->assertArrayHasKey('$id', $project);
        $this->assertArrayHasKey('name', $project);
        $this->assertArrayHasKey('platforms', $project);
        $this->assertIsArray($project['platforms']);
        $this->assertArrayNotHasKey('webhooks', $project);
        $this->assertArrayNotHasKey('keys', $project);
        $this->assertArrayNotHasKey('oAuthProviders', $project);
        $this->assertArrayNotHasKey('smtpEnabled', $project);
        $this->assertArrayNotHasKey('authLimit', $project);

        /**
         * Test Query.select with expanded attributes
         * webhooks and keys should load their subquery data when selected
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['$id', 'name', 'webhooks', 'keys'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        $project = $response['body']['projects'][0];
        $this->assertArrayHasKey('$id', $project);
        $this->assertArrayHasKey('name', $project);
        $this->assertArrayHasKey('webhooks', $project);
        $this->assertArrayHasKey('keys', $project);
        $this->assertIsArray($project['webhooks']);
        $this->assertIsArray($project['keys']);
        $this->assertArrayNotHasKey('platforms', $project);
        $this->assertArrayNotHasKey('smtpEnabled', $project);
        $this->assertArrayNotHasKey('authLimit', $project);

        /**
         * Test Query.select with wildcard '*'
         * Should return all fields like no select query
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['*'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertGreaterThan(0, count($response['body']['projects']));

        $project = $response['body']['projects'][0];
        $this->assertArrayHasKey('$id', $project);
        $this->assertArrayHasKey('name', $project);
        $this->assertArrayHasKey('teamId', $project);
        $this->assertArrayHasKey('platforms', $project);
        $this->assertArrayHasKey('webhooks', $project);
        $this->assertArrayHasKey('keys', $project);
        $this->assertArrayHasKey('oAuthProviders', $project);
        $this->assertArrayHasKey('smtpEnabled', $project);
        $this->assertArrayHasKey('smtpHost', $project);
        $this->assertArrayHasKey('authLimit', $project);
        $this->assertArrayHasKey('authDuration', $project);

        /**
         * Test Query.select with invalid attribute
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['$id', 'invalidAttribute'])->toString(),
            ],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Invalid `queries` param: Invalid query: Attribute not found in schema: invalidAttribute', $response['body']['message']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testGetProject(): void
    {
        // Create a team
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Get Project Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);

        // Create a project
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default'),
            'description' => 'My description',
            'logo' => 'https://google.com/logo.png',
            'url' => 'https://myapp.com/',
            'legalName' => 'Legal company',
            'legalCountry' => 'Slovakia',
            'legalState' => 'Custom state',
            'legalCity' => 'Košice',
            'legalAddress' => 'Main street 32',
            'legalTaxId' => 'TAXID_123456'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        // Ping 3x; only the first is recorded, so pingCount stays at 1
        for ($i = 0; $i < 3; $i++) {
            $response = $this->client->call(
                Client::METHOD_GET,
                '/ping',
                array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $id,
                ], $this->getHeaders()),
            );
            $this->assertEquals(200, $response['headers']['status-code']);
        }

        // Configure SMTP
        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/project/smtp',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $id,
                'x-appwrite-mode' => 'admin',
            ], $this->getHeaders()),
            [
                'enabled' => true,
                'senderName' => 'Custom sender',
                'senderEmail' => 'email@custom.com',
                'host' => 'maildev',
                'port' => 1025,
                'replyToEmail' => 'replyto@custom.com',
                'replyToName' => 'Reply sender',
            ],
        );
        $this->assertEquals(200, $response['headers']['status-code']);

        // Add mock numbers
        $response = $this->client->call(Client::METHOD_POST, '/project/mock-phones', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'number' => '+421123456789',
            'otp' => '123456'
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        // Add labels
        $response = $this->client->call(Client::METHOD_PUT, '/project/labels', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'labels' => ['custom1', 'custom2']
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/project/mock-phones', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'number' => '+420987654321',
            'otp' => '654321'
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        // Setup custom values for project policies
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'duration' => 135
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/user-limit', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'total' => 54
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-limit', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'total' => 7
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'total' => 9
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => true
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => true
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-alert', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => true
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-invalidation', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => true
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Create webhook
        $webhook = $this->client->call(Client::METHOD_POST, '/webhooks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'webhookId' => 'unique()',
            'name' => 'Webhook Test',
            'events' => ['users.*.create', 'users.*.update.email'],
            'url' => 'https://appwrite.io',
            'tls' => true,
            'authUsername' => 'username',
            'authPassword' => 'password',
        ]);
        $this->assertEquals(201, $webhook['headers']['status-code']);

        // Create API key
        $key = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['teams.read', 'teams.write'],
        ]);
        $this->assertEquals(201, $key['headers']['status-code']);

        // Create platform
        $platform = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'platformId' => Id::unique(),
            'type' => 'web',
            'name' => 'Web App',
            'hostname' => 'localhost',
        ]);
        $this->assertEquals(201, $platform['headers']['status-code']);

        // Configure OAuth provider
        $oauth = $this->client->call(Client::METHOD_PATCH, '/project/oauth2/github', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'clientId' => 'github-client-id',
            'clientSecret' => 'github-client-secret',
            'enabled' => false,
        ]);
        $this->assertEquals(200, $oauth['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($id, $response['body']['$id']);
        $this->assertEquals('Project Test', $response['body']['name']);

        $this->assertIsString($response['body']['$createdAt']);
        $this->assertNotEmpty($response['body']['$createdAt']);
        $this->assertNotFalse(\strtotime($response['body']['$createdAt']));

        $this->assertIsString($response['body']['$updatedAt']);
        $this->assertNotEmpty($response['body']['$updatedAt']);
        $this->assertNotFalse(\strtotime($response['body']['$updatedAt']));

        // $this->assertEquals('My description', $response['body']['description']); // No longer supported
        $this->assertEquals($team['body']['$id'], $response['body']['teamId']);
        $this->assertEquals('active', $response['body']['status']);
        // $this->assertEquals('https://google.com/logo.png', $response['body']['logo']); // No longer supported
        // $this->assertEquals('https://myapp.com/', $response['body']['url']); // No longer supported
        // $this->assertEquals('Legal company', $response['body']['legalName']); // No longer supported
        // $this->assertEquals('Slovakia', $response['body']['legalCountry']); // No longer supported
        // $this->assertEquals('Custom state', $response['body']['legalState']); // No longer supported
        // $this->assertEquals('Košice', $response['body']['legalCity']); // No longer supported
        // $this->assertEquals('Main street 32', $response['body']['legalAddress']); // No longer supported
        // $this->assertEquals('TAXID_123456', $response['body']['legalTaxId']); // No longer supported
        $this->assertEquals(135, $response['body']['authDuration']);
        $this->assertEquals(54, $response['body']['authLimit']);
        $this->assertEquals(7, $response['body']['authSessionsLimit']);
        $this->assertEquals(9, $response['body']['authPasswordHistory']);
        $this->assertTrue($response['body']['authPasswordDictionary']);
        $this->assertTrue($response['body']['authPersonalDataCheck']);
        $this->assertFalse($response['body']['authDisposableEmails']);
        $this->assertFalse($response['body']['authCanonicalEmails']);
        $this->assertFalse($response['body']['authFreeEmails']);
        $this->assertTrue($response['body']['authSessionAlerts']);
        $this->assertTrue($response['body']['authMembershipsUserName']);
        $this->assertTrue($response['body']['authMembershipsUserEmail']);
        $this->assertTrue($response['body']['authMembershipsMfa']);
        $this->assertTrue($response['body']['authMembershipsUserId']);
        $this->assertTrue($response['body']['authMembershipsUserPhone']);
        $this->assertTrue($response['body']['authInvalidateSessions']);
        $this->assertTrue($response['body']['smtpEnabled']);
        $this->assertSame('Custom sender', $response['body']['smtpSenderName']);
        $this->assertSame('email@custom.com', $response['body']['smtpSenderEmail']);
        $this->assertSame('Reply sender', $response['body']['smtpReplyToName']);
        $this->assertSame('replyto@custom.com', $response['body']['smtpReplyToEmail']);
        $this->assertSame('maildev', $response['body']['smtpHost']);
        $this->assertSame(1025, $response['body']['smtpPort']);
        $this->assertSame('', $response['body']['smtpUsername']);
        $this->assertSame('', $response['body']['smtpPassword']); // Write only
        $this->assertSame('', $response['body']['smtpSecure']);
        $this->assertSame(1, $response['body']['pingCount']);

        $this->assertIsString($response['body']['pingedAt']);
        $this->assertNotEmpty($response['body']['pingedAt']);
        $this->assertNotFalse(\strtotime($response['body']['pingedAt']));

        $this->assertCount(2, $response['body']['labels']);
        $this->assertEquals('custom1', $response['body']['labels'][0]);
        $this->assertEquals('custom2', $response['body']['labels'][1]);

        $this->assertCount(2, $response['body']['authMockNumbers']);
        $this->assertEquals('+421123456789', $response['body']['authMockNumbers'][0]['phone']);
        $this->assertEquals('+420987654321', $response['body']['authMockNumbers'][1]['phone']);
        $this->assertEquals('123456', $response['body']['authMockNumbers'][0]['otp']);
        $this->assertEquals('654321', $response['body']['authMockNumbers'][1]['otp']);

        foreach ($response['body']['authMockNumbers'] as $mockNumber) {
            $this->assertIsString($mockNumber['$createdAt']);
            $this->assertNotEmpty($mockNumber['$createdAt']);
            $this->assertNotFalse(\strtotime($mockNumber['$createdAt']));

            $this->assertIsString($mockNumber['$updatedAt']);
            $this->assertNotEmpty($mockNumber['$updatedAt']);
            $this->assertNotFalse(\strtotime($mockNumber['$updatedAt']));

            $this->assertIsString($mockNumber['phone']);
            $this->assertNotEmpty($mockNumber['phone']);

            $this->assertIsString($mockNumber['otp']);
            $this->assertNotEmpty($mockNumber['otp']);
        }

        $this->assertIsArray($response['body']['oAuthProviders']);
        $this->assertGreaterThan(0, count($response['body']['oAuthProviders']));

        $githubProvider = null;
        foreach ($response['body']['oAuthProviders'] as $provider) {
            $this->assertIsString($provider['key']);
            $this->assertNotEmpty($provider['key']);

            $this->assertIsString($provider['name']);
            $this->assertIsString($provider['appId']);
            $this->assertIsString($provider['secret']);
            $this->assertIsBool($provider['enabled']);

            if ($provider['key'] === 'github') {
                $githubProvider = $provider;
            }
        }

        $this->assertNotNull($githubProvider, 'GitHub provider not found');
        $this->assertEquals('github-client-id', $githubProvider['appId']);
        $this->assertEquals('', $githubProvider['secret']); // Write only
        $this->assertEquals(false, $githubProvider['enabled']);

        $this->assertIsArray($response['body']['platforms']);
        $this->assertCount(1, $response['body']['platforms']);
        $this->assertIsString($response['body']['platforms'][0]['$id']);
        $this->assertNotEmpty($response['body']['platforms'][0]['$id']);
        $this->assertEquals('Web App', $response['body']['platforms'][0]['name']);
        $this->assertEquals('web', $response['body']['platforms'][0]['type']);
        $this->assertEquals('localhost', $response['body']['platforms'][0]['hostname']);

        $this->assertIsString($response['body']['platforms'][0]['$createdAt']);
        $this->assertNotEmpty($response['body']['platforms'][0]['$createdAt']);
        $this->assertNotFalse(\strtotime($response['body']['platforms'][0]['$createdAt']));

        $this->assertIsString($response['body']['platforms'][0]['$updatedAt']);
        $this->assertNotEmpty($response['body']['platforms'][0]['$updatedAt']);
        $this->assertNotFalse(\strtotime($response['body']['platforms'][0]['$updatedAt']));

        $this->assertArrayHasKey('webhooks', $response['body']);
        $this->assertIsArray($response['body']['webhooks']);
        $this->assertCount(1, $response['body']['webhooks']);
        $this->assertIsString($response['body']['webhooks'][0]['$id']);
        $this->assertNotEmpty($response['body']['webhooks'][0]['$id']);
        $this->assertEquals('Webhook Test', $response['body']['webhooks'][0]['name']);
        $this->assertEquals('https://appwrite.io', $response['body']['webhooks'][0]['url']);
        $this->assertContains('users.*.create', $response['body']['webhooks'][0]['events']);
        $this->assertContains('users.*.update.email', $response['body']['webhooks'][0]['events']);
        $this->assertCount(2, $response['body']['webhooks'][0]['events']);
        $this->assertTrue($response['body']['webhooks'][0]['tls']);
        $this->assertEquals('username', $response['body']['webhooks'][0]['authUsername']);
        $this->assertSame('', $response['body']['webhooks'][0]['authPassword']); // Write only
        $this->assertTrue($response['body']['webhooks'][0]['enabled']);
        $this->assertSame('', $response['body']['webhooks'][0]['secret']); // Only on create and rotation
        $this->assertIsString($response['body']['webhooks'][0]['$createdAt']);
        $this->assertNotEmpty($response['body']['webhooks'][0]['$createdAt']);
        $this->assertNotFalse(\strtotime($response['body']['webhooks'][0]['$createdAt']));
        $this->assertIsString($response['body']['webhooks'][0]['$updatedAt']);
        $this->assertNotEmpty($response['body']['webhooks'][0]['$updatedAt']);
        $this->assertNotFalse(\strtotime($response['body']['webhooks'][0]['$updatedAt']));

        $this->assertArrayHasKey('keys', $response['body']);
        $this->assertIsArray($response['body']['keys']);
        $this->assertCount(1, $response['body']['keys']);
        $this->assertIsString($response['body']['keys'][0]['$id']);
        $this->assertNotEmpty($response['body']['keys'][0]['$id']);
        $this->assertEquals('Key Test', $response['body']['keys'][0]['name']);
        $this->assertContains('teams.read', $response['body']['keys'][0]['scopes']);
        $this->assertContains('teams.write', $response['body']['keys'][0]['scopes']);
        $this->assertCount(2, $response['body']['keys'][0]['scopes']);
        $this->assertNotEmpty($response['body']['keys'][0]['secret']);
        $this->assertEmpty($response['body']['keys'][0]['accessedAt']);
        $this->assertIsArray($response['body']['keys'][0]['sdks']);
        $this->assertCount(0, $response['body']['keys'][0]['sdks']);
        $this->assertIsString($response['body']['keys'][0]['$createdAt']);
        $this->assertNotEmpty($response['body']['keys'][0]['$createdAt']);
        $this->assertNotFalse(\strtotime($response['body']['keys'][0]['$createdAt']));
        $this->assertIsString($response['body']['keys'][0]['$updatedAt']);
        $this->assertNotEmpty($response['body']['keys'][0]['$updatedAt']);
        $this->assertNotFalse(\strtotime($response['body']['keys'][0]['$updatedAt']));

        $authsKeys = [
            'authEmailPassword',
            'authUsersAuthMagicURL',
            'authEmailOtp',
            'authAnonymous',
            'authInvites',
            'authJWT',
            'authPhone',
        ];
        foreach ($authsKeys as $authsKey) {
            $this->assertTrue($response['body'][$authsKey], 'Auth method should be enabled: ' . $authsKey);
        }
        $this->assertArrayNotHasKey('authPasskey', $response['body'], 'Older response formats never see passkeys');

        $serviceKeys = [
            'serviceStatusForAccount',
            'serviceStatusForAvatars',
            'serviceStatusForDatabases',
            'serviceStatusForTablesdb',
            'serviceStatusForLocale',
            'serviceStatusForHealth',
            'serviceStatusForProject',
            'serviceStatusForStorage',
            'serviceStatusForTeams',
            'serviceStatusForUsers',
            'serviceStatusForVcs',
            'serviceStatusForSites',
            'serviceStatusForFunctions',
            'serviceStatusForProxy',
            'serviceStatusForGraphql',
            'serviceStatusForMigrations',
            'serviceStatusForMessaging',
        ];
        foreach ($serviceKeys as $serviceKey) {
            $this->assertTrue($response['body'][$serviceKey], 'Service should be enabled: ' . $serviceKey);
        }

        $protocolKeys = [
            'protocolStatusForRest',
            'protocolStatusForGraphql',
            'protocolStatusForWebsocket',
        ];
        foreach ($protocolKeys as $protocolKey) {
            $this->assertTrue($response['body'][$protocolKey], 'Protocol should be enabled: ' . $protocolKey);
        }

        // Ensure booleans can be falsy

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => false
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => false
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-alert', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => false
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'userId' => false,
            'userEmail' => false,
            'userPhone' => false,
            'userName' => false,
            'userMFA' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-invalidation', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'enabled' => false
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Toggle auth methods, services, protocols

        $authMethods = ['email-password', 'magic-url', 'email-otp', 'anonymous', 'invites', 'jwt', 'phone'];
        foreach ($authMethods as $authMethod) {
            $response = $this->client->call(
                Client::METHOD_PATCH,
                '/project/auth-methods/' . $authMethod,
                array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $id,
                    'x-appwrite-mode' => 'admin',
                ], $this->getHeaders()),
                [
                    'enabled' => false,
                ],
            );
            $this->assertEquals(200, $response['headers']['status-code']);
        }

        $protocols = ['rest', 'graphql', 'websocket'];
        foreach ($protocols as $protocol) {
            $response = $this->client->call(
                Client::METHOD_PATCH,
                '/project/protocols/' . $protocol,
                array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $id,
                    'x-appwrite-mode' => 'admin',
                ], $this->getHeaders()),
                [
                    'enabled' => false,
                ],
            );
            $this->assertEquals(200, $response['headers']['status-code']);
        }

        $services = [
            'account',
            'avatars',
            'databases',
            'tablesdb',
            'locale',
            'health',
            'project',
            'storage',
            'teams',
            'users',
            'vcs',
            'sites',
            'functions',
            'proxy',
            'graphql',
            'migrations',
            'messaging',
        ];

        foreach ($services as $service) {
            $response = $this->client->call(
                Client::METHOD_PATCH,
                '/project/services/' . $service,
                array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $id,
                    'x-appwrite-mode' => 'admin',
                ], $this->getHeaders()),
                [
                    'enabled' => false,
                ],
            );
            $this->assertEquals(200, $response['headers']['status-code']);
        }

        // Configure SMTP
        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/project/smtp',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $id,
                'x-appwrite-mode' => 'admin',
            ], $this->getHeaders()),
            [
                'enabled' => false,
                'host' => 'customhost.com',
                'port' => 4444,
                'username' => 'myuser',
                'password' => 'mypassword',
                'secure' => 'ssl',
            ],
        );
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);

        $this->assertFalse($response['body']['authPasswordDictionary']);
        $this->assertFalse($response['body']['authPersonalDataCheck']);
        $this->assertFalse($response['body']['authSessionAlerts']);
        $this->assertFalse($response['body']['authMembershipsUserName']);
        $this->assertFalse($response['body']['authMembershipsUserEmail']);
        $this->assertFalse($response['body']['authMembershipsMfa']);
        $this->assertFalse($response['body']['authMembershipsUserId']);
        $this->assertFalse($response['body']['authMembershipsUserPhone']);
        $this->assertFalse($response['body']['authInvalidateSessions']);
        $this->assertFalse($response['body']['smtpEnabled']);
        $this->assertSame('customhost.com', $response['body']['smtpHost']);
        $this->assertSame(4444, $response['body']['smtpPort']);
        $this->assertSame('myuser', $response['body']['smtpUsername']);
        $this->assertSame('', $response['body']['smtpPassword']); // Write only
        $this->assertSame('ssl', $response['body']['smtpSecure']);

        $authsKeys = [
            'authEmailPassword',
            'authUsersAuthMagicURL',
            'authEmailOtp',
            'authAnonymous',
            'authInvites',
            'authJWT',
            'authPhone',
        ];
        foreach ($authsKeys as $authsKey) {
            $this->assertFalse($response['body'][$authsKey], 'Auth method should be disabled: ' . $authsKey);
        }

        $serviceKeys = [
            'serviceStatusForAccount',
            'serviceStatusForAvatars',
            'serviceStatusForDatabases',
            'serviceStatusForTablesdb',
            'serviceStatusForLocale',
            'serviceStatusForHealth',
            'serviceStatusForProject',
            'serviceStatusForStorage',
            'serviceStatusForTeams',
            'serviceStatusForUsers',
            'serviceStatusForVcs',
            'serviceStatusForSites',
            'serviceStatusForFunctions',
            'serviceStatusForProxy',
            'serviceStatusForGraphql',
            'serviceStatusForMigrations',
            'serviceStatusForMessaging',
        ];
        foreach ($serviceKeys as $serviceKey) {
            $this->assertFalse($response['body'][$serviceKey], 'Service should be disabled: ' . $serviceKey);
        }

        $protocolKeys = [
            'protocolStatusForRest',
            'protocolStatusForGraphql',
            'protocolStatusForWebsocket',
        ];
        foreach ($protocolKeys as $protocolKey) {
            $this->assertFalse($response['body'][$protocolKey], 'Protocol should be disabled: ' . $protocolKey);
        }

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects/empty', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
        $projectId = str_repeat('very_long_id', 25); // 12 chars * 25 = 300 chars > MongoDB max (255)

        $response = $this->client->call(Client::METHOD_GET, '/projects/'.$projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::orderDesc('accessedAt')->toString()
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::orderAsc('accessedAt')->toString()
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testGetProjectUsage(): void
    {
        $this->markTestIncomplete(
            'This test is failing right now due to functions collection.'
        );
    }

    public function testUpdateProject(): void
    {
        // Create a team
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Update Project Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // Create a project
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test 2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Project Test 2', $response['body']['name']);
        $this->assertArrayHasKey('platforms', $response['body']);
        $this->assertArrayHasKey('webhooks', $response['body']);
        $this->assertArrayHasKey('keys', $response['body']);

        $projectId = $response['body']['$id'];

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => '',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    #[Group('smtpAndTemplates')]
    public function testUpdateProjectSMTP(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];
        $smtpHost = System::getEnv('_APP_SMTP_HOST', "maildev");
        $smtpPort = intval(System::getEnv('_APP_SMTP_PORT', "1025"));
        $smtpUsername = System::getEnv('_APP_SMTP_USERNAME', 'user');
        $smtpPassword = System::getEnv('_APP_SMTP_PASSWORD', 'password');

        /**
         * Test for SUCCESS: Valid Credentials
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/smtp', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'enabled' => true,
            'senderEmail' => 'mailer@appwrite.io',
            'senderName' => 'Mailer',
            'host' => $smtpHost,
            'port' => $smtpPort,
            'username' => $smtpUsername,
            'password' => $smtpPassword,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['smtpEnabled']);
        $this->assertEquals('mailer@appwrite.io', $response['body']['smtpSenderEmail']);
        $this->assertEquals('Mailer', $response['body']['smtpSenderName']);
        $this->assertEquals($smtpHost, $response['body']['smtpHost']);
        $this->assertEquals($smtpPort, $response['body']['smtpPort']);
        $this->assertEquals($smtpUsername, $response['body']['smtpUsername']);
        // smtpPassword is write-only: the stored password must never leak in responses
        $this->assertEquals('', $response['body']['smtpPassword']);
        $this->assertEquals('', $response['body']['smtpSecure']);

        // Check the project
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['smtpEnabled']);
        $this->assertEquals('mailer@appwrite.io', $response['body']['smtpSenderEmail']);
        $this->assertEquals('Mailer', $response['body']['smtpSenderName']);
        $this->assertEquals($smtpHost, $response['body']['smtpHost']);
        $this->assertEquals($smtpPort, $response['body']['smtpPort']);
        $this->assertEquals($smtpUsername, $response['body']['smtpUsername']);
        // smtpPassword is write-only: the stored password must never leak in responses
        $this->assertEquals('', $response['body']['smtpPassword']);
        $this->assertEquals('', $response['body']['smtpSecure']);

        /**
         * Test for FAILURE: Invalid Credentials
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/smtp', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'enabled' => true,
            'senderEmail' => 'fail@appwrite.io',
            'senderName' => 'Failing Mailer',
            'host' => $smtpHost,
            'port' => $smtpPort,
            'username' => 'invalid-user',
            'password' => 'bad-password',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals(Exception::PROJECT_SMTP_CONFIG_INVALID, $response['body']['type']);
        // The message quotes the server now rather than the library, so it
        // reads "Authentication failed: 535 …". What matters is that it says
        // which of the things that could be wrong is wrong.
        $this->assertStringContainsStringIgnoringCase('authentication', $response['body']['message']);
    }

    #[Group('smtpAndTemplates')]
    public function testCreateProjectSMTPTests(): void
    {
        $smtpHost = System::getEnv('_APP_SMTP_HOST', "maildev");
        $smtpPort = intval(System::getEnv('_APP_SMTP_PORT', "1025"));
        $smtpUsername = System::getEnv('_APP_SMTP_USERNAME', 'user');
        $smtpPassword = System::getEnv('_APP_SMTP_PASSWORD', 'password');

        // Create a team
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Create Project SMTP Tests Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // Create a project
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/smtp/tests', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'emails' => ['testuser@appwrite.io', 'testusertwo@appwrite.io'],
            'senderEmail' => 'custommailer@appwrite.io',
            'senderName' => 'Custom Mailer',
            'replyTo' => 'reply@appwrite.io',
            'host' => $smtpHost,
            'port' => $smtpPort,
            'username' => $smtpUsername,
            'password' => $smtpPassword,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        $smtpProbe = function ($email) {
            $this->assertEquals('Custom SMTP email sample', $email['subject']);
        };
        $email1 = $this->getLastEmailByAddress('testuser@appwrite.io', $smtpProbe);
        $email2 = $this->getLastEmailByAddress('testusertwo@appwrite.io', $smtpProbe);

        $this->assertEquals('custommailer@appwrite.io', $email1['from'][0]['address']);
        $this->assertEquals('Custom Mailer', $email1['from'][0]['name']);
        $this->assertEquals('reply@appwrite.io', $email1['replyTo'][0]['address']);
        $this->assertEquals('Custom Mailer', $email1['replyTo'][0]['name']);
        $this->assertEquals('Custom SMTP email sample', $email1['subject']);
        $this->assertStringContainsStringIgnoringCase('working correctly', $email1['text']);
        $this->assertStringContainsStringIgnoringCase('working correctly', $email1['html']);
        $this->assertStringContainsStringIgnoringCase('251 Little Falls Drive', $email1['text']);
        $this->assertStringContainsStringIgnoringCase('251 Little Falls Drive', $email1['html']);
        $this->assertStringContainsString(APP_EMAIL_LOGO_URL, (string) $email1['html']);
        $this->assertStringContainsString('images/mails/social/github.png', (string) $email1['html']);
        // Bodies set light-mode colours inline, so the template must not ship a dark palette of its own
        $this->assertStringContainsString('<meta name="color-scheme" content="light">', (string) $email1['html']);
        $this->assertStringNotContainsString('prefers-color-scheme', (string) $email1['html']);
        $this->assertEquals('custommailer@appwrite.io', $email2['from'][0]['address']);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/smtp/tests', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'emails' => ['u1@appwrite.io', 'u2@appwrite.io', 'u3@appwrite.io', 'u4@appwrite.io', 'u5@appwrite.io', 'u6@appwrite.io', 'u7@appwrite.io', 'u8@appwrite.io', 'u9@appwrite.io', 'u10@appwrite.io'],
            'senderEmail' => 'custommailer@appwrite.io',
            'senderName' => 'Custom Mailer',
            'replyTo' => 'reply@appwrite.io',
            'host' => $smtpHost,
            'port' => $smtpPort,
            'username' => $smtpUsername,
            'password' => $smtpPassword,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/smtp/tests', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'emails' => ['u1@appwrite.io', 'u2@appwrite.io', 'u3@appwrite.io', 'u4@appwrite.io', 'u5@appwrite.io', 'u6@appwrite.io', 'u7@appwrite.io', 'u8@appwrite.io', 'u9@appwrite.io', 'u10@appwrite.io', 'u11@appwrite.io'],
            'senderEmail' => 'custommailer@appwrite.io',
            'senderName' => 'Custom Mailer',
            'replyTo' => 'reply@appwrite.io',
            'host' => $smtpHost,
            'port' => $smtpPort,
            'username' => $smtpUsername,
            'password' => $smtpPassword,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    #[Group('smtpAndTemplates')]
    public function testUpdateTemplates(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        /** Get Default Email Template */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/templates/email/verification/en-us', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Account Verification for {{project}}', $response['body']['subject']);
        $this->assertEquals('', $response['body']['senderEmail']);
        $this->assertEquals('verification', $response['body']['type']);
        $this->assertEquals('en-us', $response['body']['locale']);

        /** Update Email template, fail due to SMTP disabled */
        $projectWithoutSmtp = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Without SMTP',
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectWithoutSmtp . '/templates/email/verification/en-us', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'subject' => 'Please verify your email',
            'message' => 'Please verify your email {{url}}',
            'senderName' => 'Appwrite Custom',
            'senderEmail' => 'custom@appwrite.io',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        /** Configure custom SMTP pointing to maildev, so changing template is allowed */
        $smtpHost = 'maildev';
        $smtpPort = 1025;
        $smtpUsername = 'user';
        $smtpPassword = 'password';
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/smtp', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'enabled' => true,
            'senderEmail' => 'mailer@appwrite.io',
            'senderName' => 'Mailer',
            'host' => $smtpHost,
            'port' => $smtpPort,
            'username' => $smtpUsername,
            'password' => $smtpPassword,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /** Update Email template */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/templates/email/verification/en-us', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'subject' => 'Please verify your email',
            'message' => 'Please verify your email {{url}}',
            'senderName' => 'Appwrite Custom',
            'senderEmail' => 'custom@appwrite.io',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Please verify your email', $response['body']['subject']);
        $this->assertEquals('Appwrite Custom', $response['body']['senderName']);
        $this->assertEquals('custom@appwrite.io', $response['body']['senderEmail']);
        $this->assertEquals('verification', $response['body']['type']);
        $this->assertEquals('en-us', $response['body']['locale']);
        $this->assertEquals('Please verify your email {{url}}', $response['body']['message']);

        /** Get Updated Email Template */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/templates/email/verification/en-us', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Please verify your email', $response['body']['subject']);
        $this->assertEquals('Appwrite Custom', $response['body']['senderName']);
        $this->assertEquals('custom@appwrite.io', $response['body']['senderEmail']);
        $this->assertEquals('verification', $response['body']['type']);
        $this->assertEquals('en-us', $response['body']['locale']);
        $this->assertEquals('Please verify your email {{url}}', $response['body']['message']);
    }

    #[Group('smtpAndTemplates')]
    public function testSessionAlertLocaleFallback(): void
    {
        $smtpHost = 'maildev';
        $smtpPort = 1025;
        $smtpUsername = 'user';
        $smtpPassword = 'password';

        /** Create team */
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Session Alert Locale Fallback Test Team',
        ]);
        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        /** Create project */
        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Session Alert Locale Fallback Test',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);
        $this->assertEquals(201, $project['headers']['status-code']);
        $projectId = $project['body']['$id'];

        /** Configure custom SMTP pointing to maildev */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/smtp', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'enabled' => true,
            'senderEmail' => 'mailer@appwrite.io',
            'senderName' => 'Mailer',
            'host' => $smtpHost,
            'port' => $smtpPort,
            'username' => $smtpUsername,
            'password' => $smtpPassword,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Set custom sessionAlert template with no explicit locale.
         * When locale is omitted, the server stores it under the request's
         * default locale (en), which is the same slot used as the system-wide
         * fallback when a session's locale has no dedicated template.
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/templates/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'type' => 'sessionAlert',
            // Intentionally no locale
            'subject' => 'Fallback sign-in alert',
            'message' => 'Fallback sign-in alert body',
            'senderName' => 'Fallback Mailer',
            'senderEmail' => 'fallback@appwrite.io',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Fallback sign-in alert', $response['body']['subject']);
        $this->assertEquals('Fallback sign-in alert body', $response['body']['message']);
        $this->assertEquals('Fallback Mailer', $response['body']['senderName']);
        $this->assertEquals('fallback@appwrite.io', $response['body']['senderEmail']);

        /** Set custom sessionAlert template for Slovak locale */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/templates/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'type' => 'sessionAlert',
            'locale' => 'sk',
            'subject' => 'Slovak sign-in alert',
            'message' => 'Slovak sign-in alert body',
            'senderName' => 'Slovak Mailer',
            'senderEmail' => 'sk@appwrite.io',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Slovak sign-in alert', $response['body']['subject']);
        $this->assertEquals('Slovak sign-in alert body', $response['body']['message']);
        $this->assertEquals('Slovak Mailer', $response['body']['senderName']);
        $this->assertEquals('sk@appwrite.io', $response['body']['senderEmail']);

        /** Enable session alerts */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/auth/session-alerts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'alerts' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /** Verify alerts are enabled */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['authSessionAlerts']);

        /** Create user (email + password) in the project */
        $userEmail = 'session-alert-' . uniqid() . '@appwrite.io';
        $password = 'password';
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $userEmail,
            'password' => $password,
            'name' => 'Session Alert User',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Prime first session — the listener suppresses the alert on the very
         * first session of a user, so this session is setup only.
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $userEmail,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        /** Create a new session with no locale — expect fallback (en) template */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $userEmail,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Emails are delivered asynchronously via the mail queue, so maildev may
         * still be catching up. The probe callback forces getLastEmailByAddress
         * to keep polling until an email matching the expected `from` address
         * appears — i.e. we await the new email rather than returning an older
         * one already in the inbox from a previous session.
         */
        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) {
            $this->assertEquals('fallback@appwrite.io', $email['from'][0]['address']);
        });
        $this->assertEquals('Fallback sign-in alert', $lastEmail['subject']);
        $this->assertEquals('Fallback Mailer', $lastEmail['from'][0]['name']);
        $this->assertStringContainsString('Fallback sign-in alert body', (string) $lastEmail['html']);

        /** Create a new session with German locale — expect fallback (en) template */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-locale' => 'de',
        ], [
            'email' => $userEmail,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        /** Probe on `from` address ensures we await a fallback-shaped email */
        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) {
            $this->assertEquals('fallback@appwrite.io', $email['from'][0]['address']);
        });
        $this->assertEquals('Fallback sign-in alert', $lastEmail['subject']);
        $this->assertEquals('Fallback Mailer', $lastEmail['from'][0]['name']);
        $this->assertStringContainsString('Fallback sign-in alert body', (string) $lastEmail['html']);

        /** Create a new session with Slovak locale — expect Slovak template */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-locale' => 'sk',
        ], [
            'email' => $userEmail,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        /** Probe on `from` address ensures we await the Slovak email specifically */
        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) {
            $this->assertEquals('sk@appwrite.io', $email['from'][0]['address']);
        });
        $this->assertEquals('Slovak sign-in alert', $lastEmail['subject']);
        $this->assertEquals('Slovak Mailer', $lastEmail['from'][0]['name']);
        $this->assertStringContainsString('Slovak sign-in alert body', (string) $lastEmail['html']);

        /** Cleanup — delete the project */
        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(204, $response['headers']['status-code']);

        /** Cleanup — delete the team */
        $response = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testUpdateProjectAuthDuration(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        // Check defaults
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(TOKEN_EXPIRATION_LOGIN_LONG, $response['body']['authDuration']); // 1 Year

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/duration', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'duration' => 60, // Set session duration to 60 seconds (the policy minimum)
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Project Test', $response['body']['name']);
        $this->assertArrayHasKey('platforms', $response['body']);
        $this->assertArrayHasKey('webhooks', $response['body']);
        $this->assertArrayHasKey('keys', $response['body']);
        $this->assertEquals(60, $response['body']['authDuration']);

        $projectId = $response['body']['$id'];

        // Create New User
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'unique()',
            'email' => 'test' . rand(0, 9999) . '@example.com',
            'password' => 'password',
            'name' => 'Test User',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $userEmail = $response['body']['email'];

        // Create New User Session
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $userEmail,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $sessionCookie = $response['headers']['set-cookie'];

        // Test for SUCCESS
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'Cookie' => $sessionCookie,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        // Eventually session expires, within 75 seconds (60+variance)
        $this->assertEventually(function () use ($projectId, $sessionCookie) {
            // Get User
            $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'Cookie' => $sessionCookie,
            ]));

            $this->assertEquals(401, $response['headers']['status-code']);
        }, timeoutMs: 75 * 1000);

        // Set session duration to 10min
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/duration', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'duration' => 600, // seconds
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(600, $response['body']['authDuration']);

        // Ensure session is still expired (new duration only affects new sessions)
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'Cookie' => $sessionCookie,
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        // Return project back to normal
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/duration', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'duration' => TOKEN_EXPIRATION_LOGIN_LONG,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $projectId = $response['body']['$id'];

        // Check project is back to normal
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(TOKEN_EXPIRATION_LOGIN_LONG, $response['body']['authDuration']); // 1 Year
    }

    public function testUpdateProjectInvalidateSessions(): void
    {
        // Create a team for the test project
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Session Invalidation Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);

        // Create a test project
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Session Invalidation Test Project',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        // Check defaults
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['authInvalidateSessions']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/session-invalidation', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'enabled' => false,
        ]);
        $this->assertFalse($response['body']['authInvalidateSessions']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['authInvalidateSessions']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/session-invalidation', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'enabled' => true,
        ]);
        $this->assertTrue($response['body']['authInvalidateSessions']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['authInvalidateSessions']);
    }

    public function testUpdateProjectOAuth(): void
    {
        // Create a team
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Update Project OAuth Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // Create a project
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        $providers = \array_filter(
            require(__DIR__ . '/../../../../app/config/oAuthProviders.php'),
            fn (array $provider) => empty($provider['console']),
        );

        /**
         * Test for SUCCESS
         */
        foreach ($providers as $key => $provider) {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/oauth2', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
            ], $this->getHeaders()), [
                'provider' => $key,
                'appId' => 'AppId-' . ucfirst($key),
                'secret' => 'Secret-' . ucfirst($key),
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertEquals($id, $response['body']['$id']);

        foreach ($providers as $key => $provider) {
            $asserted = false;
            foreach ($response['body']['oAuthProviders'] as $responseProvider) {
                if ($responseProvider['key'] === $key) {
                    $this->assertEquals('AppId-' . ucfirst($key), $responseProvider['appId']);
                    $this->assertEmpty($responseProvider['secret']);
                    $this->assertFalse($responseProvider['enabled']);
                    $asserted = true;
                    break;
                }
            }

            $this->assertTrue($asserted);
        }

        // Enable providers
        $i = 0;
        foreach ($providers as $key => $provider) {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/oauth2', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
            ], $this->getHeaders()), [
                'provider' => $key,
                'enabled' => $i === 0 ? false : true // On first provider, test enabled=false
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);

            $i++;
        }

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertEquals($id, $response['body']['$id']);

        $i = 0;
        foreach ($providers as $key => $provider) {
            $asserted = false;
            foreach ($response['body']['oAuthProviders'] as $responseProvider) {
                if ($responseProvider['key'] === $key) {
                    // On first provider, test enabled=false
                    $this->assertEquals($i !== 0, $responseProvider['enabled']);
                    $asserted = true;
                    break;
                }
            }

            $this->assertTrue($asserted);

            $i++;
        }

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/oauth2', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'provider' => 'unknown',
            'appId' => 'AppId',
            'secret' => 'Secret',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateProjectAuthStatus(): void
    {
        // Create a team
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Update Project Auth Status Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // Create a project
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        $auth = require(__DIR__ . '/../../../../app/config/auth.php');
        unset($auth['passkey'], $auth['qr']); // Not exposed in these older response formats
        $originalEmail = uniqid() . 'user@localhost.test';
        $originalPassword = 'password';
        $originalName = 'User Name';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $originalEmail,
            'password' => $originalPassword,
            'name' => $originalName,
        ]);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'email' => $originalEmail,
            'password' => $originalPassword,
        ]);

        $session = $response['cookies']['a_session_' . $id];

        /**
         * Test for SUCCESS
         */
        foreach ($auth as $index => $method) {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/' . $index, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.1',
            ], $this->getHeaders()), [
                'status' => false,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);

            $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
            ], $this->getHeaders()));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertEquals(false, $response['body']['auth' . ucfirst($method['key'])]);
        }

        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(501, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'cookie' => 'a_session_' . $id . '=' . $session,
        ]), [
            'teamId' => Id::unique(),
            'name' => 'Arsenal'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $teamUid = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'cookie' => 'a_session_' . $id . '=' . $session,
        ]), [
            'email' => $email,
            'name' => 'Friend User',
            'roles' => ['admin', 'editor'],
            'url' => 'http://localhost:5000/join-us#title'
        ]);

        $this->assertEquals(501, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'cookie' => 'a_session_' . $id . '=' . $session,
        ]));

        $this->assertEquals(501, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'email' => $originalEmail,
            'password' => $originalPassword,
        ]);

        $this->assertEquals(501, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]));

        $this->assertEquals(501, $response['headers']['status-code']);

        // Cleanup

        foreach ($auth as $index => $method) {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/' . $index, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.1',
            ], $this->getHeaders()), [
                'status' => true,
            ]);
        }
    }

    public function testUpdateProjectAuthLimit(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/limit', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'limit' => 1,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        // Creating A Team
        $team = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Test Team 1',
        ]);

        $this->assertEquals(201, $team['headers']['status-code']);

        $teamId = $team['body']['$id'];
        $email = uniqid() . 'user@localhost.test';

        // Creating A User Using Team membership
        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', array_merge($this->getHeaders(), [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ]), [
            'email' => $email,
            'roles' => [],
            'url' => 'http://localhost',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $email = uniqid() . 'user@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(Exception::USER_COUNT_EXCEEDED, $response['body']['type']);
        $this->assertEquals(400, $response['headers']['status-code']);


        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/limit', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'limit' => 0,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        $email = uniqid() . 'user@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
    }

    public function testUpdateProjectAuthSessionsLimit(): void
    {
        $id = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'testUpdateProjectAuthSessionsLimit',
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/max-sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'limit' => 1,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals(1, $response['body']['authSessionsLimit']);

        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        /**
         * Create new user
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Create sessions and verify limit enforcement.
         * Each session creation triggers the session limit shutdown hook.
         * We retry session creation to handle potential cache propagation delays
         * where the shutdown hook may not see the updated maxSessions on the first attempt.
         */
        $this->assertEventually(function () use ($id, $email, $password) {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $id,
            ], [
                'email' => $email,
                'password' => $password,
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            $latestSessionId = $response['body']['$id'];
            $sessionCookie = 'a_session_' . $id . '=' . ($response['cookies']['a_session_' . $id] ?? '');

            // Small delay for shutdown hook to complete
            \usleep(500_000);

            $response = $this->client->call(Client::METHOD_GET, '/account/sessions', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $id,
                'cookie' => $sessionCookie,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $sessions = $response['body']['sessions'];

            $this->assertCount(1, $sessions);
            $this->assertEquals($latestSessionId, $sessions[0]['$id']);
        }, 30_000, 2_000);

        /**
         * Reset Limit
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/max-sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'limit' => 10,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testUpdateProjectAuthPasswordHistory(): void
    {
        $data = $this->setupProjectWithAuthLimit();
        $id = $data['projectId'];

        /**
         * Test for Success
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/password-history', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'limit' => 1,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['authPasswordHistory']);


        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        /**
         * Create new user
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $userId = $response['body']['$id'];

        // create session
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $session = $session['cookies']['a_session_' . $id];

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'cookie' => 'a_session_' . $id . '=' . $session,
        ]), [
            'oldPassword' => $password,
            'password' => $password,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $headers = array_merge($this->getHeaders(), [
            'x-appwrite-mode' => 'admin',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => $password,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);


        /**
         * Reset
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/password-history', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'limit' => 0,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['authPasswordHistory']);
    }

    public function testUpdateProjectAuthPasswordStrength(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'min' => 7,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'min' => 12,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'uppercase' => true,
            'lowercase' => true,
            'number' => true,
            'symbols' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(12, $response['body']['min']);
        $this->assertEquals(true, $response['body']['uppercase']);
        $this->assertEquals(true, $response['body']['lowercase']);
        $this->assertEquals(true, $response['body']['number']);
        $this->assertEquals(true, $response['body']['symbols']);

        $weakPassword = 'password123!';
        $validPassword = 'Password123!';
        $email = uniqid() . 'user@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'weak-account@localhost.test',
            'password' => $weakPassword,
            'name' => 'Weak Account',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge($this->getHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'weak-user@localhost.test',
            'password' => $weakPassword,
            'name' => 'Weak User',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $validPassword,
            'name' => 'Password Strength User',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ], [
            'email' => $email,
            'password' => $validPassword,
        ]);

        $this->assertEquals(201, $session['headers']['status-code']);
        $session = $session['cookies']['a_session_' . $id];

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'cookie' => 'a_session_' . $id . '=' . $session,
        ]), [
            'oldPassword' => $validPassword,
            'password' => $weakPassword,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        });
        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => $userId,
            'secret' => $tokens['secret'],
            'password' => $weakPassword,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $headers = array_merge($this->getHeaders(), [
            'x-appwrite-mode' => 'admin',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => $weakPassword,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'min' => 8,
            'uppercase' => false,
            'lowercase' => false,
            'number' => false,
            'symbols' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(8, $response['body']['min']);
        $this->assertEquals(false, $response['body']['uppercase']);
        $this->assertEquals(false, $response['body']['lowercase']);
        $this->assertEquals(false, $response['body']['number']);
        $this->assertEquals(false, $response['body']['symbols']);
    }

    #[Group('smtpAndTemplates')]
    #[Group('projectsCRUD')]
    public function testUpdateMockNumbers(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        /**
         * Test for Failure
         */

        /** Trying to pass an empty body to the endpoint */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), []);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Param "numbers" is not optional.', $response['body']['message']);

        /** Trying to pass body with incorrect structure */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                'phone' => '+1655513432',
                'otp' => '123456'
            ]
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Invalid `numbers` param: Value must a valid array no longer than 10 items and Invalid payload structure. Please check the "phone" and "otp" fields', $response['body']['message']);

        /** Trying to pass an OTP longer than 6 characters*/
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                [
                    'phone' => '+1655513432',
                    'otp' => '12345678'
                ]
            ]
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Invalid `numbers` param: Value must a valid array no longer than 10 items and Invalid OTP. Please make sure the OTP is a 6 digit number', $response['body']['message']);

        /** Trying to pass an OTP shorter than 6 characters*/
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                [
                    'phone' => '+1655513432',
                    'otp' => '123'
                ]
            ]
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Invalid `numbers` param: Value must a valid array no longer than 10 items and Invalid OTP. Please make sure the OTP is a 6 digit number', $response['body']['message']);

        /** Trying to pass an OTP with non numeric characters */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                [
                    'phone' => '+1655513432',
                    'otp' => '123re2'
                ]
            ]
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Invalid `numbers` param: Value must a valid array no longer than 10 items and Invalid OTP. Please make sure the OTP is a 6 digit number', $response['body']['message']);

        /** Trying to pass an invalid phone number  */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                [
                    'phone' => '1655234',
                    'otp' => '123456'
                ]
            ]
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Invalid `numbers` param: Value must a valid array no longer than 10 items and Phone number must start with a \'+\' can have a maximum of fifteen digits.', $response['body']['message']);

        /** Trying to pass a number longer than 15 digits  */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                [
                    'phone' => '+1234567890987654',
                    'otp' => '123456'
                ]
            ]
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Invalid `numbers` param: Value must a valid array no longer than 10 items and Phone number must start with a \'+\' can have a maximum of fifteen digits.', $response['body']['message']);

        /** Trying to pass duplicate numbers  */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                [
                    'phone' => '+1655513432',
                    'otp' => '123456'
                ],
                [
                    'phone' => '+1655513432',
                    'otp' => '123456'
                ]
            ]
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('Duplicate phone numbers are not allowed.', $response['body']['message']);

        $numbers = [];
        for ($i = 0; $i < 11; $i++) {
            $numbers[] = [
                'phone' => '+1655513432',
                'otp' => '123456'
            ];
        }

        /** Trying to pass more than 10 values */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => $numbers
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertStringContainsString('Value must a valid array no longer than 10 items', (string) $response['body']['message']);

        /**
         * Test for success
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => []
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/mock-numbers', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'numbers' => [
                [
                    'phone' => '+1655513432',
                    'otp' => '123456'
                ]
            ]
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Create phone session for this project and check if the mock number is used
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/phone', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => 'unique()',
            'phone' => '+1655513432',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['userId'];

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => $userId,
            'secret' => '654321', // Try a random code
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => $userId,
            'secret' => '123456',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
    }

    public function testUpdateProjectAuthPasswordDictionary(): void
    {
        $data = $this->setupProjectWithAuthLimit();
        $id = $data['projectId'];

        $password = 'password';
        $name = 'User Name';

        /**
         * Test for Success
         */

        /**
         * create account
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'user@localhost.test',
            'password' => $password,
            'name' => $name,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        /**
         * Create user
         */
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge($this->getHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'user@localhost.test',
            'password' => 'password',
            'name' => 'Cristiano Ronaldo',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Enable Disctionary
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/password-dictionary', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(true, $response['body']['authPasswordDictionary']);

        /**
         * Test for failure
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'user@localhost.test',
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Create user
         */
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge($this->getHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'user@localhost.test',
            'password' => 'password',
            'name' => 'Cristiano Ronaldo',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $headers = array_merge($this->getHeaders(), [
            'x-appwrite-mode' => 'admin',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => $password,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);


        /**
         * Reset
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/password-history', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'limit' => 0,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['authPasswordHistory']);

        /**
         * Reset
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/password-dictionary', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'enabled' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(false, $response['body']['authPasswordDictionary']);
    }

    public function testUpdateDisallowPersonalData(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        /**
         * Enable Disallowing of Personal Data
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/personal-data', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(true, $response['body']['authPersonalDataCheck']);

        /**
         * Test for failure
         */
        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'username';
        $userId = Id::unique();

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'email' => $email,
            'password' => $email,
            'name' => $name,
            'userId' => $userId
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals(400, $response['body']['code']);
        $this->assertEquals(Exception::USER_PASSWORD_PERSONAL_DATA, $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'email' => $email,
            'password' => $name,
            'name' => $name,
            'userId' => $userId
        ]);

        $phone = '+123456789';
        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge($this->getHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ]), [
            'email' => $email,
            'password' => $phone,
            'name' => $name,
            'userId' => $userId,
            'phone' => $phone
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals(400, $response['body']['code']);
        $this->assertEquals(Exception::USER_PASSWORD_PERSONAL_DATA, $response['body']['type']);

        /** Test for success */
        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'username';
        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'email' => $email,
            'password' => $password,
            'name' => $name,
            'userId' => $userId
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge($this->getHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ]), [
            // Empty password
            'email' => uniqid() . 'user@localhost.test',
            'name' => 'User',
            'userId' => Id::unique(),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $email = uniqid() . 'user@localhost.test';
        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge($this->getHeaders(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin',
        ]), [
            'email' => $email,
            'password' => $password,
            'name' => $name,
            'userId' => $userId,
            'phone' => $phone
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);


        /**
         * Reset
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/auth/personal-data', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders()), [
            'enabled' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(false, $response['body']['authPersonalDataCheck']);
    }

    public function testUpdateProjectApiStatus(): void
    {
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'teamId' => Id::unique(),
            'name' => 'Project Test',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertNotEmpty($team['body']['$id']);

        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $this->assertNotEmpty($project['body']['$id']);

        $id = $project['body']['$id'];
        $protocols = ['rest', 'graphql', 'websocket'];

        /**
         * Test for Disabled using old format (api + status)
         */
        foreach ($protocols as $key) {

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/api', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]), [
                'api' => $key,
                'status' => false,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);

            $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertEquals(false, $response['body']['protocolStatusFor' . ucfirst($key)]);
        }

        /**
         * Test for Enabled using old format (api + status)
         */
        foreach ($protocols as $key) {

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/api', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]), [
                'api' => $key,
                'status' => true,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);

            $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertEquals(true, $response['body']['protocolStatusFor' . ucfirst($key)]);
        }
    }

    public function testUpdateProjectApiStatusRealtimeBackwardsCompat(): void
    {
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'teamId' => Id::unique(),
            'name' => 'Project Test',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);

        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);

        $id = $project['body']['$id'];

        /**
         * Test that "realtime" gets renamed to "websocket" via request filter
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/api', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.0',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'api' => 'realtime',
            'status' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(false, $response['body']['protocolStatusForWebsocket']);

        // Re-enable via old "realtime" name
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/api', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.0',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'api' => 'realtime',
            'status' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(true, $response['body']['protocolStatusForWebsocket']);
    }

    public function testUpdateProjectServiceStatusAdmin(): array
    {
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'teamId' => Id::unique(),
            'name' => 'Project Test',
        ]);
        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertNotEmpty($team['body']['$id']);

        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'projectId' => Id::unique(),
            'name' => 'Project Test',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $this->assertNotEmpty($project['body']['$id']);

        $id = $project['body']['$id'];
        $services = require(__DIR__ . '/../../../../app/config/services.php');

        /**
         * Test for Disabled
         */
        foreach ($services as $service) {
            if (!$service['optional']) {
                continue;
            }

            $key = $service['key'] ?? '';

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/service', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]), [
                'service' => $key,
                'status' => false,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);

            $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertEquals(false, $response['body']['serviceStatusFor' . ucfirst($key)]);
        }

        /**
         * Admin request must succeed
         */

        $response = $this->client->call(Client::METHOD_GET, '/functions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            // 'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-project' => $id,
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin'
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        foreach ($services as $service) {
            if (!$service['optional']) {
                continue;
            }

            $key = $service['key'] ?? '';

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/service/', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
            ], $this->getHeaders()), [
                'service' => $key,
                'status' => true,
            ]);
        }

        return ['projectId' => $id];
    }

    public function testUpdateProjectServiceStatus(): void
    {
        $data = $this->setupProjectWithServicesDisabled();
        $id = $data['projectId'];

        $services = require(__DIR__ . '/../../../../app/config/services.php');

        /**
         * Test for Disabled
         */
        foreach ($services as $service) {
            if (!$service['optional']) {
                continue;
            }

            $key = $service['key'] ?? '';

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/service', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]), [
                'service' => $key,
                'status' => false,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);

            $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertEquals(false, $response['body']['serviceStatusFor' . ucfirst($key)]);
        }

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/functions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ], $this->getHeaders()));

        $this->assertEquals(403, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
        ]), [
            'teamId' => Id::unique(),
            'name' => 'Arsenal'
        ]);

        $this->assertEquals(403, $response['headers']['status-code']);

        // Cleanup

        foreach ($services as $service) {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/service/', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
            ], $this->getHeaders()), [
                'service' => $service,
                'status' => true,
            ]);
        }
    }

    public function testUpdateProjectServiceStatusServer(): void
    {
        $data = $this->setupProjectWithServicesDisabled();
        $id = $data['projectId'];

        $services = require(__DIR__ . '/../../../../app/config/services.php');

        /**
         * Test for Disabled
         */
        foreach ($services as $service) {
            if (!$service['optional']) {
                continue;
            }

            $key = $service['key'] ?? '';

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/service', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]), [
                'service' => $key,
                'status' => false,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);

            $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ]));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertEquals(false, $response['body']['serviceStatusFor' . ucfirst($key)]);
        }

        // Create API Key
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['functions.read', 'teams.write'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $keyId = $response['body']['$id'];
        $keySecret = $response['body']['secret'];

        /**
         * Request with API Key must succeed
         */
        $response = $this->client->call(Client::METHOD_GET, '/functions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $keySecret,
            'x-sdk-name' => 'python'
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $keySecret,
            'x-sdk-name' => 'php'
        ]), [
            'teamId' => Id::unique(),
            'name' => 'Arsenal'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * SDKs send display names, and integrations such as the Terraform provider
         * identify themselves; both must be recorded in the lowercase form.
         */
        foreach (['Go', 'Terraform', 'Python'] as $sdk) {
            $response = $this->client->call(Client::METHOD_GET, '/functions', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $id,
                'x-appwrite-key' => $keySecret,
                'x-sdk-name' => $sdk,
            ]));

            $this->assertEquals(200, $response['headers']['status-code']);
        }

        /** Check that the API key has been updated */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('sdks', $response['body']);
        $this->assertCount(4, $response['body']['sdks']);
        $this->assertContains('python', $response['body']['sdks']);
        $this->assertContains('php', $response['body']['sdks']);
        $this->assertContains('go', $response['body']['sdks']);
        $this->assertContains('terraform', $response['body']['sdks']);
        $this->assertArrayHasKey('accessedAt', $response['body']);
        $this->assertNotEmpty($response['body']['accessedAt']);

        // Cleanup

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), []);

        $this->assertEquals(204, $response['headers']['status-code']);

        foreach ($services as $service) {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $id . '/service/', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.0',
            ], $this->getHeaders()), [
                'service' => $service,
                'status' => true,
            ]);
        }
    }

    public function testCreateProjectWebhook(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        $response = $this->client->call(Client::METHOD_POST, '/webhooks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'webhookId' => 'unique()',
            'name' => 'Webhook Test',
            'events' => ['users.*.create', 'users.*.update.email'],
            'url' => 'https://appwrite.io',
            'tls' => true,
            'authUsername' => 'username',
            'authPassword' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertContains('users.*.create', $response['body']['events']);
        $this->assertContains('users.*.update.email', $response['body']['events']);
        $this->assertCount(2, $response['body']['events']);
        $this->assertEquals('https://appwrite.io', $response['body']['url']);
        $this->assertIsBool($response['body']['tls']);
        $this->assertEquals(true, $response['body']['tls']);
        $this->assertEquals('username', $response['body']['authUsername']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/webhooks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'webhookId' => 'unique()',
            'name' => 'Webhook Test',
            'events' => ['account.unknown', 'users.*.update.email'],
            'url' => 'https://appwrite.io',
            'tls' => true,
            'authUsername' => 'username',
            'authPassword' => 'password',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/webhooks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'webhookId' => 'unique()',
            'name' => 'Webhook Test',
            'events' => ['users.*.create', 'users.*.update.email'],
            'url' => 'invalid://appwrite.io',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testListProjectWebhook(): void
    {
        $data = $this->setupProjectWithWebhook();
        $id = $data['projectId'];

        $response = $this->client->call(Client::METHOD_GET, '/webhooks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        // In parallel mode, multiple tests may create webhooks on the same project
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);

        /**
         * Test for FAILURE
         */
    }

    public function testGetProjectWebhook(): void
    {
        $data = $this->setupProjectWithWebhook();
        $id = $data['projectId'];
        $webhookId = $data['webhookId'];

        $response = $this->client->call(Client::METHOD_GET, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($webhookId, $response['body']['$id']);
        $this->assertContains('users.*.create', $response['body']['events']);
        $this->assertContains('users.*.update.email', $response['body']['events']);
        $this->assertCount(2, $response['body']['events']);
        $this->assertEquals('https://appwrite.io', $response['body']['url']);
        $this->assertEquals('username', $response['body']['authUsername']);
        $this->assertSame('', $response['body']['authPassword']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/webhooks/error', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateProjectWebhook(): void
    {
        $data = $this->setupProjectWithWebhook();
        $id = $data['projectId'];
        $webhookId = $data['webhookId'];

        $response = $this->client->call(Client::METHOD_PUT, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'name' => 'Webhook Test Update',
            'events' => ['users.*.delete', 'users.*.sessions.*.delete', 'buckets.*.files.*.create'],
            'url' => 'https://appwrite.io/new',
            'tls' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($webhookId, $response['body']['$id']);
        $this->assertEquals('Webhook Test Update', $response['body']['name']);
        $this->assertContains('users.*.delete', $response['body']['events']);
        $this->assertContains('users.*.sessions.*.delete', $response['body']['events']);
        $this->assertContains('buckets.*.files.*.create', $response['body']['events']);
        $this->assertCount(3, $response['body']['events']);
        $this->assertEquals('https://appwrite.io/new', $response['body']['url']);
        $this->assertIsBool($response['body']['tls']);
        $this->assertEquals(false, $response['body']['tls']);
        $this->assertEquals('username', $response['body']['authUsername']);
        $this->assertEquals('', $response['body']['authPassword']);

        $response = $this->client->call(Client::METHOD_GET, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($webhookId, $response['body']['$id']);
        $this->assertEquals('Webhook Test Update', $response['body']['name']);
        $this->assertContains('users.*.delete', $response['body']['events']);
        $this->assertContains('users.*.sessions.*.delete', $response['body']['events']);
        $this->assertContains('buckets.*.files.*.create', $response['body']['events']);
        $this->assertCount(3, $response['body']['events']);
        $this->assertEquals('https://appwrite.io/new', $response['body']['url']);
        $this->assertIsBool($response['body']['tls']);
        $this->assertEquals(false, $response['body']['tls']);
        $this->assertEquals('username', $response['body']['authUsername']);
        $this->assertEquals('', $response['body']['authPassword']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'name' => 'Webhook Test Update',
            'events' => ['users.*.delete', 'users.*.sessions.*.delete', 'buckets.*.files.*.unknown'],
            'url' => 'https://appwrite.io/new',
            'tls' => false,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'name' => 'Webhook Test Update',
            'events' => ['users.*.delete', 'users.*.sessions.*.delete', 'buckets.*.files.*.create'],
            'url' => 'appwrite.io/new',
            'tls' => false,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'name' => 'Webhook Test Update',
            'events' => ['users.*.delete', 'users.*.sessions.*.delete', 'buckets.*.files.*.create'],
            'url' => 'invalid://appwrite.io/new',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateProjectWebhookSignature(): void
    {
        $data = $this->setupProjectWithWebhook();
        $id = $data['projectId'];
        $webhookId = $data['webhookId'];
        $signatureKey = $data['signatureKey'];

        $response = $this->client->call(Client::METHOD_PATCH, '/webhooks/' . $webhookId . '/secret', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['secret']);
        $this->assertNotEquals($signatureKey, $response['body']['secret']);
    }

    public function testDeleteProjectWebhook(): void
    {
        // Create a fresh project with webhook for deletion test
        $projectData = $this->setupProjectData();
        $id = $projectData['projectId'];

        // Create a webhook to delete
        $response = $this->client->call(Client::METHOD_POST, '/webhooks', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), [
            'webhookId' => 'unique()',
            'name' => 'Webhook To Delete',
            'events' => ['users.*.create'],
            'url' => 'https://appwrite.io',
            'tls' => true,
            'authUsername' => 'username',
            'authPassword' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $webhookId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_DELETE, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/webhooks/' . $webhookId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/webhooks/error', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    // Keys

    public function testCreateProjectKey(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['teams.read', 'teams.write'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Key Test', $response['body']['name']);
        $this->assertContains('teams.read', $response['body']['scopes']);
        $this->assertContains('teams.write', $response['body']['scopes']);
        $this->assertNotEmpty($response['body']['secret']);
        $this->assertArrayHasKey('sdks', $response['body']);
        $this->assertEmpty($response['body']['sdks']);
        $this->assertArrayHasKey('accessedAt', $response['body']);
        $this->assertEmpty($response['body']['accessedAt']);

        /**
         * Test for SUCCESS without key ID
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Key Custom',
            'scopes' => ['teams.read', 'teams.write'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        /**
         * Test for SUCCESS with custom ID
         */
        $customKeyId = \uniqid() . 'custom-id';
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => $customKeyId,
            'name' => 'Key Custom',
            'scopes' => ['teams.read', 'teams.write'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertSame($customKeyId, $response['body']['$id']);

        /**
         * Test for FAILURE with custom ID
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => $customKeyId,
            'name' => 'Key Custom',
            'scopes' => ['teams.read', 'teams.write'],
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);

        /**
         * Test for SUCCESS with magic string ID
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => 'unique()',
            'name' => 'Key Custom',
            'scopes' => ['teams.read', 'teams.write'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotSame('unique()', $response['body']['$id']);

        $data = array_merge($data, [
            'keyId' => $response['body']['$id'],
            'secret' => $response['body']['secret']
        ]);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['unknown'],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }


    public function testListProjectKey(): void
    {
        $data = $this->setupProjectWithKey();
        $id = $data['projectId'];

        /** Create a second key with an expiry for query testing */
        $expireDate = DateTime::addSeconds(new \DateTime(), 3600);
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Key Test 2',
            'scopes' => ['users.read'],
            'expire' => $expireDate,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $key2Id = $response['body']['$id'];

        /** List all keys (no queries) — count depends on how many test methods ran before this in the same worker */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $totalKeys = $response['body']['total'];
        $this->assertGreaterThanOrEqual(2, $totalKeys);
        $this->assertCount($totalKeys, $response['body']['keys']);

        /** List keys with limit */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['keys']);
        $this->assertEquals($totalKeys, $response['body']['total']);

        /** List keys with offset */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::offset(1)->toString(),
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount($totalKeys - 1, $response['body']['keys']);
        $this->assertEquals($totalKeys, $response['body']['total']);

        /** List keys with cursor after */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $data['keyId']]))->toString(),
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['keys']);
        $this->assertEquals($totalKeys, $response['body']['total']);

        /** List keys filtering by expire (lessThan now — should match none) */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::lessThan('expire', (new \DateTime())->format('Y-m-d H:i:s'))->toString(),
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        /** List keys filtering by expire (greaterThan now — should match the key with expiry) */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::greaterThan('expire', (new \DateTime())->format('Y-m-d H:i:s'))->toString(),
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        // In parallel mode, multiple tests may create keys on the same project
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);

        /**
         * Test for FAILURE
         */

        /** Test invalid query attribute */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('secret', ['test'])->toString(),
            ]
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        /** Test invalid cursor */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'invalid']))->toString(),
            ]
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }


    public function testGetProjectKey(): void
    {
        $data = $this->setupProjectWithKey();
        $id = $data['projectId'];
        $keyId = $data['keyId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($keyId, $response['body']['$id']);
        $this->assertEquals('Key Test', $response['body']['name']);
        $this->assertContains('teams.read', $response['body']['scopes']);
        $this->assertContains('teams.write', $response['body']['scopes']);
        $this->assertCount(2, $response['body']['scopes']);
        $this->assertNotEmpty($response['body']['secret']);
        $this->assertArrayHasKey('sdks', $response['body']);
        $this->assertEmpty($response['body']['sdks']);
        $this->assertArrayHasKey('accessedAt', $response['body']);
        $this->assertEmpty($response['body']['accessedAt']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys/error', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testValidateProjectKey(): void
    {
        $data = $this->setupProjectData();
        $projectId = $data['projectId'];
        $teamId = $data['teamId'];

        /**
         * Test for SUCCESS
         */

        // Expiring key
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $projectId . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['users.write'],
            'expire' => DateTime::addSeconds(new \DateTime(), 3600),
        ]);

        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $response['body']['secret']
        ], [
            'userId' => Id::unique(),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        // No expiry
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $projectId . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['health.read'],
            'expire' => null,
        ]);

        $response = $this->client->call(Client::METHOD_GET, '/health', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $response['body']['secret']
        ], []);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */

        // Expired key
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $projectId . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['health.read'],
            'expire' => DateTime::addSeconds(new \DateTime(), -3600),
        ]);

        $response = $this->client->call(Client::METHOD_GET, '/health', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $response['body']['secret']
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        // Invalid key
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $this->assertNotEmpty($bucket['body']['$id']);

        $bucketId = $bucket['body']['$id'];

        $response = $this->client->call(Client::METHOD_GET, "/storage/buckets/{$bucketId}/files", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => 'invalid-key'
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        // Invalid scopes
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $projectId . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['teams.read'],
            'expire' => DateTime::addSeconds(new \DateTime(), 3600),
        ]);

        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $response['body']['secret']
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        // Invalid key from different project
        $response = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Project Test 2',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $project2Id = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $project2Id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['health.read'],
            'expire' => DateTime::addSeconds(new \DateTime(), 3600),
        ]);

        $response = $this->client->call(Client::METHOD_GET, '/health', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $response['body']['secret']
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }


    public function testUpdateProjectKey(): void
    {
        $data = $this->setupProjectWithKey();
        $id = $data['projectId'];
        $keyId = $data['keyId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'Key Test Update',
            'scopes' => ['users.read', 'users.write', 'collections.read', 'tables.read'],
            'expire' => DateTime::addSeconds(new \DateTime(), 360),
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($keyId, $response['body']['$id']);
        $this->assertEquals('Key Test Update', $response['body']['name']);
        $this->assertContains('users.read', $response['body']['scopes']);
        $this->assertContains('users.write', $response['body']['scopes']);
        $this->assertContains('collections.read', $response['body']['scopes']);
        $this->assertContains('tables.read', $response['body']['scopes']);
        $this->assertCount(4, $response['body']['scopes']);
        $this->assertArrayHasKey('sdks', $response['body']);
        $this->assertEmpty($response['body']['sdks']);
        $this->assertArrayHasKey('accessedAt', $response['body']);
        $this->assertEmpty($response['body']['accessedAt']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($keyId, $response['body']['$id']);
        $this->assertEquals('Key Test Update', $response['body']['name']);
        $this->assertContains('users.read', $response['body']['scopes']);
        $this->assertContains('users.write', $response['body']['scopes']);
        $this->assertContains('collections.read', $response['body']['scopes']);
        $this->assertContains('tables.read', $response['body']['scopes']);
        $this->assertCount(4, $response['body']['scopes']);
        $this->assertArrayHasKey('sdks', $response['body']);
        $this->assertEmpty($response['body']['sdks']);
        $this->assertArrayHasKey('accessedAt', $response['body']);
        $this->assertEmpty($response['body']['accessedAt']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'Key Test Update',
            'scopes' => ['users.read', 'users.write', 'collections.read', 'unknown'],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testDeleteProjectKey(): void
    {
        // Create a fresh key for deletion testing (cannot use cached key)
        $projectData = $this->setupProjectData();
        $id = $projectData['projectId'];

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Key For Deletion',
            'scopes' => ['teams.read', 'teams.write'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $keyId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/keys/error', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testCreateProjectKeyOutdated(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        $response = $this->client->call(Client::METHOD_POST, '/mock/api-key-unprefixed', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'projectId' => $id
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertContains('users.read', $response['body']['scopes']);
        $this->assertNotEmpty($response['body']['secret']);
        $this->assertStringStartsNotWith(API_KEY_STANDARD . '_', $response['body']['secret']);

        $keyId = $response['body']['$id'];
        $secret = $response['body']['secret'];

        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $secret
        ], []);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/keys/' . $keyId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);
    }

    // JWT Keys

    public function testJWTKey(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        // Create JWT key
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.2',
        ], $this->getHeaders()), [
            'duration' => 5,
            'scopes' => ['users.read'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);
        $this->assertNotEmpty($response['body']['projectId']);
        $this->assertSame($id, $response['body']['projectId']);

        $jwt = $response['body']['jwt'];

        // Ensure JWT key works
        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $jwt,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('users', $response['body']);

        // Ensure JWT key respect scopes
        $response = $this->client->call(Client::METHOD_GET, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $jwt,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        // Ensure JWT key expires
        \sleep(10);

        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $jwt,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    // Platforms

    public function testCreateProjectPlatform(): void
    {
        $data = $this->setupProjectData();
        $id = $data['projectId'];

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'web',
            'name' => 'Web App',
            'hostname' => 'localhost',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('web', $response['body']['type']);
        $this->assertEquals('Web App', $response['body']['name']);
        $this->assertEquals('', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('localhost', $response['body']['hostname']);

        $data = array_merge($data, ['platformWebId' => $response['body']['$id']]);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'flutter-ios',
            'name' => 'Flutter App (iOS)',
            'key' => 'com.example.ios',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Origianlly flutter-ios, but new version renames
        $this->assertEquals('Flutter App (iOS)', $response['body']['name']);
        $this->assertEquals('com.example.ios', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $data = array_merge($data, ['platformFultteriOSId' => $response['body']['$id']]);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'flutter-android',
            'name' => 'Flutter App (Android)',
            'key' => 'com.example.android',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('android', $response['body']['type']); // Origianlly flutter-android, but new version renames
        $this->assertEquals('Flutter App (Android)', $response['body']['name']);
        $this->assertEquals('com.example.android', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $data = array_merge($data, ['platformFultterAndroidId' => $response['body']['$id']]);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'flutter-web',
            'name' => 'Flutter App (Web)',
            'hostname' => 'flutter.appwrite.io',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('web', $response['body']['type']); // Origianlly flutter-web, but new version renames
        $this->assertEquals('Flutter App (Web)', $response['body']['name']);
        $this->assertEquals('', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('flutter.appwrite.io', $response['body']['hostname']);

        $data = array_merge($data, ['platformFultterWebId' => $response['body']['$id']]);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-ios',
            'name' => 'iOS App',
            'key' => 'com.example.ios',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Origianlly apple-ios, but new version renames
        $this->assertEquals('iOS App', $response['body']['name']);
        $this->assertEquals('com.example.ios', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $data = array_merge($data, ['platformAppleIosId' => $response['body']['$id']]);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-macos',
            'name' => 'macOS App',
            'key' => 'com.example.macos',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Origianlly apple-macos, but new version renames
        $this->assertEquals('macOS App', $response['body']['name']);
        $this->assertEquals('com.example.macos', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $data = array_merge($data, ['platformAppleMacOsId' => $response['body']['$id']]);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-watchos',
            'name' => 'watchOS App',
            'key' => 'com.example.watchos',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Origianlly apple-watchos, but new version renames
        $this->assertEquals('watchOS App', $response['body']['name']);
        $this->assertEquals('com.example.watchos', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $data = array_merge($data, ['platformAppleWatchOsId' => $response['body']['$id']]);

        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-tvos',
            'name' => 'tvOS App',
            'key' => 'com.example.tvos',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Origianlly apple-tvos, but new version renames
        $this->assertEquals('tvOS App', $response['body']['name']);
        $this->assertEquals('com.example.tvos', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $data = array_merge($data, ['platformAppleTvOsId' => $response['body']['$id']]);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'unknown',
            'name' => 'Web App',
            'hostname' => 'localhost',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testListProjectPlatform(): void
    {
        $data = $this->setupProjectWithPlatform();
        $id = $data['projectId'];

        $this->assertEventually(function () use ($id) {
            $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.8.0',
            ], $this->getHeaders()), []);

            $this->assertEquals(200, $response['headers']['status-code']);
            // In parallel mode, multiple tests may create platforms on the same project
            // The setup creates 8 platforms, so we should have at least that many
            $this->assertGreaterThanOrEqual(8, $response['body']['total']);
        });

        /**
         * Test for FAILURE
         */
    }

    public function testGetProjectPlatform(): void
    {
        $data = $this->setupProjectWithPlatform();
        $id = $data['projectId'];

        $platformWebId = $data['platformWebId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformWebId, $response['body']['$id']);
        $this->assertEquals('web', $response['body']['type']);
        $this->assertEquals('Web App', $response['body']['name']);
        $this->assertEquals('', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('localhost', $response['body']['hostname']);

        $platformFultteriOSId = $data['platformFultteriOSId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformFultteriOSId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformFultteriOSId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']);
        $this->assertEquals('Flutter App (iOS)', $response['body']['name']);
        $this->assertEquals('com.example.ios', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformFultterAndroidId = $data['platformFultterAndroidId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformFultterAndroidId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformFultterAndroidId, $response['body']['$id']);
        $this->assertEquals('android', $response['body']['type']);
        $this->assertEquals('Flutter App (Android)', $response['body']['name']);
        $this->assertEquals('com.example.android', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformFultterWebId = $data['platformFultterWebId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformFultterWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformFultterWebId, $response['body']['$id']);
        $this->assertEquals('web', $response['body']['type']);
        $this->assertEquals('Flutter App (Web)', $response['body']['name']);
        $this->assertEquals('', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('flutter.appwrite.io', $response['body']['hostname']);

        $platformAppleIosId = $data['platformAppleIosId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleIosId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleIosId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']);
        $this->assertEquals('iOS App', $response['body']['name']);
        $this->assertEquals('com.example.ios', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformAppleMacOsId = $data['platformAppleMacOsId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleMacOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleMacOsId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']);
        $this->assertEquals('macOS App', $response['body']['name']);
        $this->assertEquals('com.example.macos', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformAppleWatchOsId = $data['platformAppleWatchOsId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleWatchOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleWatchOsId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']);
        $this->assertEquals('watchOS App', $response['body']['name']);
        $this->assertEquals('com.example.watchos', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformAppleTvOsId = $data['platformAppleTvOsId'];

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleTvOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleTvOsId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']);
        $this->assertEquals('tvOS App', $response['body']['name']);
        $this->assertEquals('com.example.tvos', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/error', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateProjectPlatform(): void
    {
        $data = $this->setupProjectWithPlatform();
        $id = $data['projectId'];

        $platformWebId = $data['platformWebId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Web App 2',
            'hostname' => 'localhost-new',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformWebId, $response['body']['$id']);
        $this->assertEquals('web', $response['body']['type']);
        $this->assertEquals('Web App 2', $response['body']['name']);
        $this->assertEquals('', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('localhost-new', $response['body']['hostname']);

        $platformFultteriOSId = $data['platformFultteriOSId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformFultteriOSId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Flutter App (iOS) 2',
            'key' => 'com.example.ios2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformFultteriOSId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Origianlly flutter-ios, but new version renames
        $this->assertEquals('Flutter App (iOS) 2', $response['body']['name']);
        $this->assertEquals('com.example.ios2', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformFultterAndroidId = $data['platformFultterAndroidId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformFultterAndroidId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Flutter App (Android) 2',
            'key' => 'com.example.android2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformFultterAndroidId, $response['body']['$id']);
        $this->assertEquals('android', $response['body']['type']); // Origianlly flutter-android, but new version renames
        $this->assertEquals('Flutter App (Android) 2', $response['body']['name']);
        $this->assertEquals('com.example.android2', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformFultterWebId = $data['platformFultterWebId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformFultterWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Flutter App (Web) 2',
            'hostname' => 'flutter2.appwrite.io',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformFultterWebId, $response['body']['$id']);
        $this->assertEquals('web', $response['body']['type']); // Originally flutter-web, but new version renames
        $this->assertEquals('Flutter App (Web) 2', $response['body']['name']);
        $this->assertEquals('', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('flutter2.appwrite.io', $response['body']['hostname']);

        $platformAppleIosId = $data['platformAppleIosId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformAppleIosId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'iOS App 2',
            'key' => 'com.example.ios2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleIosId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Originally apple-ios, but new version renames
        $this->assertEquals('iOS App 2', $response['body']['name']);
        $this->assertEquals('com.example.ios2', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformAppleMacOsId = $data['platformAppleMacOsId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformAppleMacOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'macOS App 2',
            'key' => 'com.example.macos2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleMacOsId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Originally apple-macos, but new version renames
        $this->assertEquals('macOS App 2', $response['body']['name']);
        $this->assertEquals('com.example.macos2', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformAppleWatchOsId = $data['platformAppleWatchOsId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformAppleWatchOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'watchOS App 2',
            'key' => 'com.example.watchos2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleWatchOsId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Originally apple-watchos, but new version renames
        $this->assertEquals('watchOS App 2', $response['body']['name']);
        $this->assertEquals('com.example.watchos2', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        $platformAppleTvOsId = $data['platformAppleTvOsId'];

        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/' . $platformAppleTvOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'tvOS App 2',
            'key' => 'com.example.tvos2',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($platformAppleTvOsId, $response['body']['$id']);
        $this->assertEquals('apple', $response['body']['type']); // Originally apple-tvos, but new version renames
        $this->assertEquals('tvOS App 2', $response['body']['name']);
        $this->assertEquals('com.example.tvos2', $response['body']['key']);
        $this->assertEquals('', $response['body']['store']);
        $this->assertEquals('', $response['body']['hostname']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/projects/' . $id . '/platforms/error', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'name' => 'Flutter App (Android) 2',
            'key' => 'com.example.android2',
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testDeleteProjectPlatform(): void
    {
        // Create a fresh project with platforms for deletion testing (cannot use cached platforms)
        $projectData = $this->setupProjectData();
        $id = $projectData['projectId'];

        // Create web platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'web',
            'name' => 'Web App',
            'hostname' => 'localhost',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformWebId = $response['body']['$id'];

        // Create flutter-ios platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'flutter-ios',
            'name' => 'Flutter App (iOS)',
            'key' => 'com.example.ios',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformFultteriOSId = $response['body']['$id'];

        // Create flutter-android platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'flutter-android',
            'name' => 'Flutter App (Android)',
            'key' => 'com.example.android',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformFultterAndroidId = $response['body']['$id'];

        // Create flutter-web platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'flutter-web',
            'name' => 'Flutter App (Web)',
            'hostname' => 'flutter.appwrite.io',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformFultterWebId = $response['body']['$id'];

        // Create apple-ios platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-ios',
            'name' => 'iOS App',
            'key' => 'com.example.ios',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformAppleIosId = $response['body']['$id'];

        // Create apple-macos platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-macos',
            'name' => 'macOS App',
            'key' => 'com.example.macos',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformAppleMacOsId = $response['body']['$id'];

        // Create apple-watchos platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-watchos',
            'name' => 'watchOS App',
            'key' => 'com.example.watchos',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformAppleWatchOsId = $response['body']['$id'];

        // Create apple-tvos platform
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $id . '/platforms', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), [
            'type' => 'apple-tvos',
            'name' => 'tvOS App',
            'key' => 'com.example.tvos',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $platformAppleTvOsId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformFultteriOSId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformFultteriOSId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformFultterAndroidId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformFultterAndroidId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformFultterWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformFultterWebId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformAppleIosId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleIosId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformAppleMacOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleMacOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformAppleWatchOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleWatchOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id . '/platforms/' . $platformAppleTvOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $id . '/platforms/' . $platformAppleTvOsId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.8.0',
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/webhooks/error', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-mode' => 'admin'
        ], $this->getHeaders()), []);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testDeleteProject(): array
    {
        $data = [];

        // Create a team and a project
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Amazing Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertEquals('Amazing Team', $team['body']['name']);
        $this->assertNotEmpty($team['body']['$id']);

        $teamId = $team['body']['$id'];

        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Amazing Project',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $this->assertEquals('Amazing Project', $project['body']['name']);
        $this->assertEquals($teamId, $project['body']['teamId']);
        $this->assertNotEmpty($project['body']['$id']);

        $projectId = $project['body']['$id'];

        // Ensure I can get both team and project
        $team = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $team['headers']['status-code']);

        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(200, $project['headers']['status-code']);

        // Delete Project
        $project = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $project['headers']['status-code']);

        // Ensure I can get team but not a project
        $team = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $team['headers']['status-code']);

        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()));

        $this->assertEquals(404, $project['headers']['status-code']);

        return $data;
    }

    /**
     * An import file waits in the imports directory until its migration runs,
     * so a project deleted in that window must take the file with it.
     */
    public function testDeleteProjectRemovesPendingImports(): void
    {
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Imports Team',
        ]);
        $this->assertSame(200, $team['headers']['status-code']);

        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Imports Project',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);
        $this->assertSame(201, $project['headers']['status-code']);
        $projectId = $project['body']['$id'];

        $directory = APP_STORAGE_IMPORTS . '/app-' . $projectId;
        $this->assertTrue(\mkdir($directory, 0755, true));
        $this->assertNotFalse(\file_put_contents($directory . '/' . Id::unique() . '_' . Id::unique() . '.csv', "\$id,name\nrow,pending\n"));

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(204, $response['headers']['status-code']);

        $this->assertEventually(function () use ($directory) {
            \clearstatcache();
            $this->assertDirectoryDoesNotExist($directory);
        }, 30_000, 500);
    }

    public function testDeleteSharedProject(): void
    {
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Amazing Team',
        ]);

        $teamId = $team['body']['$id'];

        // Ensure deleting one project does not affect another project
        $project1 = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Amazing Project 1',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $project2 = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Amazing Project 2',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $project1Id = $project1['body']['$id'];
        $project2Id = $project2['body']['$id'];

        // Create user in each project
        $key1 = $this->client->call(Client::METHOD_POST, '/projects/' . $project1Id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['users.read', 'users.write'],
        ]);

        $user1 = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project1Id,
            'x-appwrite-key' => $key1['body']['secret'],
        ], [
            'userId' => Id::unique(),
            'email' => 'test1@appwrite.io',
            'password' => 'password',
        ]);

        $this->assertEquals(201, $user1['headers']['status-code']);

        $key2 = $this->client->call(Client::METHOD_POST, '/projects/' . $project2Id . '/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Key Test',
            'scopes' => ['users.read', 'users.write'],
        ]);

        $user2 = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project2Id,
            'x-appwrite-key' => $key2['body']['secret'],
        ], [
            'userId' => Id::unique(),
            'email' => 'test2@appwrite.io',
            'password' => 'password',
        ]);

        $this->assertEquals(201, $user2['headers']['status-code']);

        // Delete project 1
        $project1 = $this->client->call(Client::METHOD_DELETE, '/projects/' . $project1Id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $project1['headers']['status-code']);

        // Ensure project 2 user is still there
        $this->assertEventually(function () use ($user2, $project2Id, $key2) {
            $response = $this->client->call(Client::METHOD_GET, '/users/' . $user2['body']['$id'], [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project2Id,
                'x-appwrite-key' => $key2['body']['secret'],
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
        });

        // Create another user in project 2 in case read hits stale cache
        $user3 = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project2Id,
            'x-appwrite-key' => $key2['body']['secret'],
        ], [
            'userId' => Id::unique(),
            'email' => 'test3@appwrite.io'
        ]);

        $this->assertEquals(201, $user3['headers']['status-code']);
    }

    public function testCreateProjectVariable(): void
    {
        $data = $this->setupProjectData();

        /**
         * Test for SUCCESS
         */
        $variable = $this->client->call(Client::METHOD_POST, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'variableId' => 'unique()',
            'key' => 'APP_TEST_CREATE',
            'value' => 'TESTINGVALUE',
            'secret' => false
        ]);

        $this->assertEquals(201, $variable['headers']['status-code']);
        $this->assertEquals('APP_TEST_CREATE', $variable['body']['key']);
        $this->assertEquals('TESTINGVALUE', $variable['body']['value']);
        $this->assertFalse($variable['body']['secret']);

        // test for secret variable
        $variable = $this->client->call(Client::METHOD_POST, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'variableId' => 'unique()',
            'key' => 'APP_TEST_CREATE_1',
            'value' => 'TESTINGVALUE_1',
            'secret' => true
        ]);

        $this->assertEquals(201, $variable['headers']['status-code']);
        $this->assertEquals('APP_TEST_CREATE_1', $variable['body']['key']);
        $this->assertEmpty($variable['body']['value']);

        /**
         * Test for FAILURE
         */
        // Test for duplicate key
        $variable = $this->client->call(Client::METHOD_POST, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'variableId' => 'unique()',
            'key' => 'APP_TEST_CREATE',
            'value' => 'ANOTHERTESTINGVALUE'
        ]);

        $this->assertEquals(409, $variable['headers']['status-code']);

        // Test for invalid key
        $variable = $this->client->call(Client::METHOD_POST, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'variableId' => 'unique()',
            'key' => str_repeat("A", 256),
            'value' => 'TESTINGVALUE'
        ]);

        $this->assertEquals(400, $variable['headers']['status-code']);

        // Test for invalid value
        $variable = $this->client->call(Client::METHOD_POST, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'variableId' => 'unique()',
            'key' => 'LONGKEY',
            'value' => str_repeat("#", 8193),
        ]);

        $this->assertEquals(400, $variable['headers']['status-code']);
    }

    public function testListVariables(): void
    {
        $data = $this->setupProjectWithVariable();

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_GET, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, count($response['body']['variables']));
        $this->assertGreaterThanOrEqual(2, $response['body']['total']);
    }

    public function testGetVariable(): void
    {
        $data = $this->setupProjectWithVariable();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/project/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST", $response['body']['key']);
        $this->assertEquals("TESTINGVALUE", $response['body']['value']);

        $response = $this->client->call(Client::METHOD_GET, '/project/variables/' . $data['secretVariableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_1", $response['body']['key']);
        $this->assertEmpty($response['body']['value']);
        $this->assertTrue($response['body']['secret']);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_GET, '/project/variables/NON_EXISTING_VARIABLE', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateVariable(): void
    {
        $data = $this->setupProjectWithVariable();
        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE',
            'value' => 'TESTINGVALUEUPDATED'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE", $response['body']['key']);
        $this->assertEquals("TESTINGVALUEUPDATED", $response['body']['value']);

        $variable = $this->client->call(Client::METHOD_GET, '/project/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE", $variable['body']['key']);
        $this->assertEquals("TESTINGVALUEUPDATED", $variable['body']['value']);

        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/' . $data['secretVariableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE_1',
            'value' => 'TESTINGVALUEUPDATED_1'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_1", $response['body']['key']);
        $this->assertEmpty($response['body']['value']);

        $variable = $this->client->call(Client::METHOD_GET, '/project/variables/' . $data['secretVariableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(200, $variable['headers']['status-code']);
        $this->assertEquals("APP_TEST_UPDATE_1", $variable['body']['key']);
        $this->assertEmpty($variable['body']['value']);

        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/' . $data['secretVariableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE_1',
            'secret' => false,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        // In parallel mode, other tests may create variables on the same project
        $this->assertGreaterThanOrEqual(2, count($response['body']['variables']));
        // Verify our updated variables exist (may not be at specific positions)
        $variableKeys = array_column($response['body']['variables'], 'key');
        $this->assertContains("APP_TEST_UPDATE", $variableKeys);
        $this->assertContains("APP_TEST_UPDATE_1", $variableKeys);

        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'value' => 'TESTINGVALUEUPDATED_2'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame('TESTINGVALUEUPDATED_2', $response['body']['value']);
        $this->assertSame('APP_TEST_UPDATE', $response['body']['key']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(400, $response['headers']['status-code']);

        $longKey = str_repeat("A", 256);
        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'key' => $longKey,
            'value' => 'TESTINGVALUEUPDATED'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $longValue = str_repeat("#", 8193);
        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/' . $data['variableId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE',
            'value' => $longValue
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/project/variables/NON_EXISTING_VARIABLE', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $data['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'key' => 'APP_TEST_UPDATE',
            'value' => 'TESTINGVALUEUPDATED'
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testDeleteVariable(): void
    {
        // Create a fresh project with variables for deletion testing
        $projectData = $this->setupProjectData();

        // Create a non-secret variable
        $variable = $this->client->call(Client::METHOD_POST, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectData['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'variableId' => 'unique()',
            'key' => 'APP_TEST_DELETE',
            'value' => 'TESTINGVALUE',
            'secret' => false
        ]);

        $this->assertEquals(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Create a secret variable
        $variable = $this->client->call(Client::METHOD_POST, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectData['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()), [
            'variableId' => 'unique()',
            'key' => 'APP_TEST_DELETE_1',
            'value' => 'TESTINGVALUE_1',
            'secret' => true
        ]);

        $this->assertEquals(201, $variable['headers']['status-code']);
        $secretVariableId = $variable['body']['$id'];

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_DELETE, '/project/variables/' . $variableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectData['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/project/variables/' . $secretVariableId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectData['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/project/variables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectData['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        // In parallel mode, other tests may have created variables on the same project
        // Verify our deleted variables no longer exist by checking their IDs are not present
        $variableIds = array_column($response['body']['variables'], '$id');
        $this->assertNotContains($variableId, $variableIds);
        $this->assertNotContains($secretVariableId, $variableIds);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_DELETE, '/project/variables/NON_EXISTING_VARIABLE', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectData['projectId'],
            'x-appwrite-mode' => 'admin',
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testProjectLabels(): void
    {
        // Setup: Prepare team
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Query Select Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // Setup: Prepare project
        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Test project - Labels 1',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $this->assertIsArray($project['body']['labels']);
        $this->assertCount(0, $project['body']['labels']);
        $projectId = $project['body']['$id'];

        // Apply labels
        $project = $this->client->call(Client::METHOD_PUT, '/projects/' . $projectId . '/labels', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'labels' => ['vip', 'imagine', 'blocked']
        ]);

        $this->assertEquals(200, $project['headers']['status-code']);
        $this->assertIsArray($project['body']['labels']);
        $this->assertCount(3, $project['body']['labels']);
        $this->assertEquals('vip', $project['body']['labels'][0]);
        $this->assertEquals('imagine', $project['body']['labels'][1]);
        $this->assertEquals('blocked', $project['body']['labels'][2]);

        // Update labels
        $project = $this->client->call(Client::METHOD_PUT, '/projects/' . $projectId . '/labels', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'labels' => ['nonvip', 'imagine']
        ]);
        $this->assertEquals(200, $project['headers']['status-code']);
        $this->assertIsArray($project['body']['labels']);
        $this->assertCount(2, $project['body']['labels']);
        $this->assertEquals('nonvip', $project['body']['labels'][0]);
        $this->assertEquals('imagine', $project['body']['labels'][1]);

        // Filter by labels
        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['nonvip'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(1, $projects['body']['total']);
        $this->assertEquals($projectId, $projects['body']['projects'][0]['$id']);

        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['vip'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(0, $projects['body']['total']);

        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['imagine'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(1, $projects['body']['total']);
        $this->assertEquals($projectId, $projects['body']['projects'][0]['$id']);

        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['nonvip', 'imagine'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(1, $projects['body']['total']);
        $this->assertEquals($projectId, $projects['body']['projects'][0]['$id']);

        // Setup: Second project with only imagine label
        $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Test project - Labels 2',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default')
        ]);

        $this->assertEquals(201, $project['headers']['status-code']);
        $this->assertIsArray($project['body']['labels']);
        $this->assertCount(0, $project['body']['labels']);
        $projectId2 = $project['body']['$id'];

        $project = $this->client->call(Client::METHOD_PUT, '/projects/' . $projectId2 . '/labels', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'labels' => ['vip', 'imagine']
        ]);
        $this->assertEquals(200, $project['headers']['status-code']);
        $this->assertIsArray($project['body']['labels']);
        $this->assertCount(2, $project['body']['labels']);
        $this->assertEquals('vip', $project['body']['labels'][0]);
        $this->assertEquals('imagine', $project['body']['labels'][1]);

        // List of imagine has both
        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['imagine'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(2, $projects['body']['total']);
        $this->assertEquals($projectId, $projects['body']['projects'][0]['$id']);
        $this->assertEquals($projectId2, $projects['body']['projects'][1]['$id']);

        // List of vip only has second
        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['vip'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(1, $projects['body']['total']);
        $this->assertEquals($projectId2, $projects['body']['projects'][0]['$id']);

        // List of vip and imagine has second
        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['vip'])->toString(),
                Query::contains('labels', ['imagine'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(1, $projects['body']['total']);
        $this->assertEquals($projectId2, $projects['body']['projects'][0]['$id']);

        // List of vip or imagine has second
        $projects = $this->client->call(Client::METHOD_GET, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders()), [
            'queries' => [
                Query::contains('labels', ['vip', 'imagine'])->toString(),
            ]
        ]);
        $this->assertEquals(200, $projects['headers']['status-code']);
        $this->assertEquals(2, $projects['body']['total']);
        $this->assertEquals($projectId, $projects['body']['projects'][0]['$id']);
        $this->assertEquals($projectId2, $projects['body']['projects'][1]['$id']);

        // Cleanup
        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId2, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    #[Group('ciIgnore')]
    public function testProjectSpecificPermissionsForListProjects(): void
    {
        $teamId = Id::unique();
        $projectIdA = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test A',
        ], $teamId);
        $projectIdB = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test B',
        ], $teamId, false);

        $testUserEmail = 'test-' . Id::unique() . '@localhost.test';
        $testUserName = 'Test User';

        [ 'membershipId' => $testUserMembershipId ] = $this->setupUserMembership([
            'teamId' => $teamId,
            'email' => $testUserEmail,
            'name' => $testUserName,
            'roles' => ["owner"],
        ]);

        $testCases = [
            [
                'roles' => ["owner"],
                'successProjectIds' => [$projectIdA, $projectIdB],
            ],
            [
                'roles' => ["project-$projectIdA-owner"],
                'successProjectIds' => [$projectIdA],
            ],
            [
                'roles' => ["project-$projectIdB-developer"],
                'successProjectIds' => [$projectIdB],
            ]
        ];

        // Setup session
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $testUserEmail,
            'password' => 'password',
        ]);
        $token = $session['cookies']['a_session_' . $this->getProject()['$id']];

        foreach ($testCases as $testCase) {
            $this->updateMembershipRole($teamId, $testUserMembershipId, $testCase['roles']);

            $response = $this->client->call(Client::METHOD_GET, '/projects', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.4',
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']);
            $this->assertCount(\count($testCase['successProjectIds']), $response['body']['projects']);

            $returnedProjectIds = \array_column($response['body']['projects'], '$id');
            foreach ($testCase['successProjectIds'] as $projectId) {
                $this->assertContains($projectId, $returnedProjectIds);
            }
        }
    }

    #[Group('projectsCRUD')]
    public function testProjectSpecificPermissionsPrefixCollision(): void
    {
        // Two projects whose IDs are prefix siblings: 'A' is a string prefix of 'B'. A
        // project-scoped role for B ("project-{B}-owner") must grant access to B only. The
        // admin-role match keys off an exact 'project-{projectId}-' boundary; a prefix-only
        // check (str_starts_with 'project-' . $projectIdA) would have leaked B's grant onto A.
        $teamId = Id::unique();
        $base = 'pfx' . \substr(\bin2hex(\random_bytes(5)), 0, 8);
        $projectIdA = $base;
        $projectIdB = $base . '2';

        $this->setupProject(['projectId' => $projectIdA, 'name' => 'Prefix A'], $teamId);
        $this->setupProject(['projectId' => $projectIdB, 'name' => 'Prefix B'], $teamId, false);

        $testUserEmail = 'test-' . Id::unique() . '@localhost.test';
        [ 'membershipId' => $membershipId ] = $this->setupUserMembership([
            'teamId' => $teamId,
            'email' => $testUserEmail,
            'name' => 'Prefix User',
            'roles' => ['owner'],
        ]);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $testUserEmail,
            'password' => 'password',
        ]);
        $token = $session['cookies']['a_session_' . $this->getProject()['$id']];

        // Grant a role on project B only. The member must see B and never the prefix sibling A.
        $this->updateMembershipRole($teamId, $membershipId, ["project-$projectIdB-owner"]);

        $response = $this->client->call(Client::METHOD_GET, '/projects', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $returnedProjectIds = \array_column($response['body']['projects'], '$id');
        $this->assertContains($projectIdB, $returnedProjectIds);
        $this->assertNotContains($projectIdA, $returnedProjectIds);

        // The member can read project B directly, but not the prefix-sibling A.
        $getB = $this->client->call(Client::METHOD_GET, '/projects/' . $projectIdB, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
        ]);
        $this->assertEquals(200, $getB['headers']['status-code']);

        $getA = $this->client->call(Client::METHOD_GET, '/projects/' . $projectIdA, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
        ]);
        $this->assertNotEquals(200, $getA['headers']['status-code']);
    }

    #[Group('projectsCRUD')]
    public function testProjectSpecificPermissionsForOrganizationProjects(): void
    {
        $teamId = Id::unique();
        $projectIdA = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Organization Project A',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ], $teamId);
        $projectIdB = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Organization Project B',
            'region' => System::getEnv('_APP_REGION', 'default'),
        ], $teamId, false);

        $email = 'test-' . Id::unique() . '@localhost.test';
        ['membershipId' => $membershipId] = $this->setupUserMembership([
            'teamId' => $teamId,
            'email' => $email,
            'name' => 'Project Member',
            'roles' => ['owner'],
        ]);
        $this->updateMembershipRole($teamId, $membershipId, ["project-$projectIdA-developer"]);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $cookie = 'a_session_' . $this->getProject()['$id'] . '=' . $session['cookies']['a_session_' . $this->getProject()['$id']];

        $consoleHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $teamId,
        ];
        $adminHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $cookie,
            'x-appwrite-project' => $projectIdA,
            'x-appwrite-mode' => 'admin',
        ];

        /**
         * Test for SUCCESS
         */
        foreach ([$consoleHeaders, $adminHeaders] as $headers) {
            $key = $this->client->call(Client::METHOD_POST, '/organization/projects/' . $projectIdA . '/keys', $headers, [
                'keyId' => Id::unique(),
                'name' => 'Project A Key',
                'scopes' => ['users.read'],
            ]);
            $this->assertSame(201, $key['headers']['status-code']);

            $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectIdA, $headers);
            $this->assertSame(200, $project['headers']['status-code']);

            $project = $this->client->call(Client::METHOD_PATCH, '/organization/projects/' . $projectIdA, $headers, [
                'name' => 'Organization Project A',
            ]);
            $this->assertSame(200, $project['headers']['status-code']);
        }

        /**
         * Test for FAILURE
         */
        foreach ([$consoleHeaders, $adminHeaders] as $headers) {
            $key = $this->client->call(Client::METHOD_POST, '/organization/projects/' . $projectIdB . '/keys', $headers, [
                'keyId' => Id::unique(),
                'name' => 'Project B Key',
                'scopes' => ['users.read'],
            ]);
            $this->assertSame(401, $key['headers']['status-code']);

            $keys = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectIdB . '/keys', $headers);
            $this->assertSame(401, $keys['headers']['status-code']);

            $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectIdB, $headers);
            $this->assertContains($project['headers']['status-code'], [401, 404]);

            $project = $this->client->call(Client::METHOD_PATCH, '/organization/projects/' . $projectIdB, $headers, [
                'name' => 'Renamed',
            ]);
            $this->assertSame(401, $project['headers']['status-code']);

            $project = $this->client->call(Client::METHOD_DELETE, '/organization/projects/' . $projectIdB, $headers);
            $this->assertSame(401, $project['headers']['status-code']);

            $project = $this->client->call(Client::METHOD_POST, '/organization/projects', $headers, [
                'projectId' => Id::unique(),
                'name' => 'New Project',
                'region' => System::getEnv('_APP_REGION', 'default'),
            ]);
            $this->assertSame(401, $project['headers']['status-code']);

            $projects = $this->client->call(Client::METHOD_GET, '/organization/projects', $headers);
            $this->assertSame(200, $projects['headers']['status-code']);
            $projectIds = \array_column($projects['body']['projects'], '$id');
            $this->assertContains($projectIdA, $projectIds);
            $this->assertNotContains($projectIdB, $projectIds);
            $this->assertSame(1, $projects['body']['total']);
        }

        $project = $this->client->call(Client::METHOD_GET, '/organization/projects/' . $projectIdB, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $teamId,
        ], $this->getHeaders()));
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame('Organization Project B', $project['body']['name']);
    }

    #[Group('ciIgnore')]
    public function testProjectSpecificPermissionsForUpdateProject(): void
    {
        $teamId = Id::unique();
        $projectIdA = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test A',
        ], $teamId);
        $projectIdB = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test B',
        ], $teamId, false);

        $testUserEmail = 'test-' . Id::unique() . '@localhost.test';
        $testUserName = 'Test User';

        [ 'membershipId' => $testUserMembershipId ] = $this->setupUserMembership([
            'teamId' => $teamId,
            'email' => $testUserEmail,
            'name' => $testUserName,
            'roles' => ["owner"],
        ]);

        $testCases = [
            [
                'roles' => ["owner"],
                'successProjectIds' => [$projectIdA, $projectIdB],
                'failureProjectIds' => [],
            ],
            [
                'roles' => ["project-$projectIdA-owner"],
                'successProjectIds' => [$projectIdA],
                'failureProjectIds' => [$projectIdB],
            ],
            [
                'roles' => ["project-$projectIdB-developer"],
                'successProjectIds' => [$projectIdB],
                'failureProjectIds' => [$projectIdA],
            ]
        ];

        // Setup session
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $testUserEmail,
            'password' => 'password',
        ]);
        $token = $session['cookies']['a_session_' . $this->getProject()['$id']];

        foreach ($testCases as $testCase) {
            $this->updateMembershipRole($teamId, $testUserMembershipId, $testCase['roles']);

            foreach ($testCase['successProjectIds'] as $projectId) {
                $newProjectName = 'Updated Project Name ' . Id::unique();
                // Success: User should be able to update the project they have access to.
                $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId, [
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-response-format' => '1.9.4',
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
                ], [
                    'name' => $newProjectName,
                ]);
                $this->assertEquals(200, $response['headers']['status-code']);
                $this->assertNotEmpty($response['body']);
                $this->assertEquals($newProjectName, $response['body']['name']);
            }

            foreach ($testCase['failureProjectIds'] as $projectId) {
                $newProjectName = 'Updated Project Name ' . Id::unique();
                // Failure: User should not be able to update the project they do not have access to.
                $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId, [
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-response-format' => '1.9.4',
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
                ], [
                    'name' => $newProjectName,
                ]);
                $this->assertTrue($response['headers']['status-code'] === 401 || $response['headers']['status-code'] === 404);
            }
        }
    }

    #[Group('ciIgnore')]
    public function testProjectSpecificPermissionsForDeleteProject(): void
    {
        $teamId = Id::unique();
        $projectIdA = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test A',
        ], $teamId);
        $projectIdB = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test B',
        ], $teamId, false);
        $projectIdC = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test C',
        ], $teamId, false);
        $projectIdD = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test D',
        ], $teamId, false);
        $projectIdE = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test E',
        ], $teamId, false);

        $testUserEmail = 'test-' . Id::unique() . '@localhost.test';
        $testUserName = 'Test User';

        [ 'membershipId' => $testUserMembershipId ] = $this->setupUserMembership([
            'teamId' => $teamId,
            'email' => $testUserEmail,
            'name' => $testUserName,
            'roles' => ["owner"],
        ]);

        $testCases = [
            [
                'roles' => ["owner"],
                'successProjectIds' => [$projectIdA],
                'failureProjectIds' => [],
            ],
            [
                'roles' => ["developer"],
                'successProjectIds' => [$projectIdB, $projectIdC],
                'failureProjectIds' => [],
            ],
            [
                'roles' => ["project-$projectIdD-owner"],
                'successProjectIds' => [$projectIdD],
                'failureProjectIds' => [$projectIdE],
            ],
        ];

        // Setup session
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $testUserEmail,
            'password' => 'password',
        ]);
        $token = $session['cookies']['a_session_' . $this->getProject()['$id']];

        foreach ($testCases as $testCase) {
            $this->updateMembershipRole($teamId, $testUserMembershipId, $testCase['roles']);

            foreach ($testCase['successProjectIds'] as $projectId) {
                // Success: User should be able to delete the project they have access to.
                $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, [
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
                ]);
                $this->assertEquals(204, $response['headers']['status-code']);
            }

            foreach ($testCase['failureProjectIds'] as $projectId) {
                // Failure: User should not be able to delete the project they do not have access to.
                $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, [
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
                ]);
                $this->assertTrue($response['headers']['status-code'] === 401 || $response['headers']['status-code'] === 404);
            }
        }
    }

    /**
     * Test project specific permissions for project resources, in this case 'function variables'.
     */
    #[Group('ciIgnore')]
    public function testProjectSpecificPermissionsForProjectResources(): void
    {
        $teamId = Id::unique();
        $projectIdA = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test A',
        ], $teamId);
        $projectIdB = $this->setupProject([
            'projectId' => Id::unique(),
            'name' => 'Project Test B',
        ], $teamId, false);

        $testUserEmail = 'test-' . Id::unique() . '@localhost.test';
        $testUserName = 'Test User';

        [ 'membershipId' => $testUserMembershipId ] = $this->setupUserMembership([
            'teamId' => $teamId,
            'email' => $testUserEmail,
            'name' => $testUserName,
            'roles' => ["owner"],
        ]);

        $testCases = [
            [
                'roles' => ["owner"],
                'successProjectIds' => [$projectIdA, $projectIdB],
                'failureProjectIds' => [],
            ],
            [
                'roles' => ["project-$projectIdA-developer"],
                'successProjectIds' => [$projectIdA],
                'failureProjectIds' => [$projectIdB],
            ],
            [
                'roles' => ["project-$projectIdB-developer"],
                'successProjectIds' => [$projectIdB],
                'failureProjectIds' => [$projectIdA],
            ]
        ];

        // Setup session
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $testUserEmail,
            'password' => 'password',
        ]);
        $token = $session['cookies']['a_session_' . $this->getProject()['$id']];

        // Setup functions
        $functionId = Id::unique();
        $this->setupFunction($projectIdA, $functionId, $token);
        $this->setupFunction($projectIdB, $functionId, $token);

        foreach ($testCases as $testCase) {
            $this->updateMembershipRole($teamId, $testUserMembershipId, $testCase['roles']);

            foreach ($testCase['successProjectIds'] as $projectId) {
                $variableId = Id::unique();
                $response = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/variables', [
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $projectId,
                    'x-appwrite-mode' => 'admin',
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
                ], [
                    'variableId' => $variableId,
                    'key' => 'APP_TEST_' . $variableId,
                    'value' => 'TESTINGVALUE',
                    'secret' => false
                ]);

                $this->assertEquals(201, $response['headers']['status-code']);
                $this->assertEquals('APP_TEST_' . $variableId, $response['body']['key']);
                $this->assertEquals('TESTINGVALUE', $response['body']['value']);
            }

            foreach ($testCase['failureProjectIds'] as $projectId) {
                $variableId = Id::unique();
                $response = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/variables', [
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $projectId,
                    'x-appwrite-mode' => 'admin',
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $token,
                ], [
                    'variableId' => $variableId,
                    'key' => 'APP_TEST_' . $variableId,
                    'value' => 'TESTINGVALUE',
                    'secret' => false
                ]);

                $this->assertTrue($response['headers']['status-code'] === 401 || $response['headers']['status-code'] === 404);
            }
        }
    }

    public function testPasswordRecoveryUrlParams(): void
    {
        // With search params
        $url = 'http://localhost/auth/signin?id=abcd1234&tenant=efgh5678&domain=example.com&referred=0';

        $response = $this->client->call(
            Client::METHOD_POST,
            '/account/recovery',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'userId' => Id::unique(),
                'email' => $this->getUser()['email'],
                'url' => $url,
            ]
        );

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userId']);

        // The emailed link carries the account's ID; the response does not reveal it
        $userId = $this->getUser()['$id'];

        $userEmail = $this->getUser()['email'];

        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) use ($url) {
            $this->assertStringContainsString(\htmlspecialchars($url, ENT_QUOTES, 'UTF-8'), (string) ($email['html'] ?? ''));
        });

        $this->assertEquals('Password Reset for ' . $this->getProject()['name'], $lastEmail['subject']);

        $expectedUrl = $url . "&userId=" . $userId . "&secret=";

        $this->assertStringContainsString(\htmlspecialchars($expectedUrl, ENT_QUOTES, 'UTF-8'), (string) $lastEmail['html']);

        // With search params, with mobile backlink
        $url = 'appwriteio://signin?id=abcd1234&tenant=efgh5678&domain=example.com&referred=0';

        $response = $this->client->call(
            Client::METHOD_POST,
            '/account/recovery',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'userId' => Id::unique(),
                'email' => $userEmail,
                'url' => $url,
            ]
        );

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userId']);

        $userId = $this->getUser()['$id'];

        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) use ($url) {
            $this->assertStringContainsString(\htmlspecialchars($url, ENT_QUOTES, 'UTF-8'), (string) ($email['html'] ?? ''));
        });

        $this->assertEquals('Password Reset for ' . $this->getProject()['name'], $lastEmail['subject']);

        $expectedUrl = $url . "&userId=" . $userId . "&secret=";

        $this->assertStringContainsString(\htmlspecialchars($expectedUrl, ENT_QUOTES, 'UTF-8'), (string) $lastEmail['html']);

        // Without search params
        $url = 'http://localhost/auth/signin';

        $response = $this->client->call(
            Client::METHOD_POST,
            '/account/recovery',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'userId' => Id::unique(),
                'email' => $userEmail,
                'url' => $url,
            ]
        );

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userId']);

        $userId = $this->getUser()['$id'];

        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) use ($url, $userId) {
            $this->assertStringContainsString($url . '?userId=' . $userId, (string) ($email['html'] ?? ''));
        });

        $this->assertEquals('Password Reset for ' . $this->getProject()['name'], $lastEmail['subject']);

        $expectedUrl = $url . "?userId=" . $userId . "&secret=";

        $this->assertStringContainsString(\htmlspecialchars($expectedUrl, ENT_QUOTES, 'UTF-8'), (string) $lastEmail['html']);

        // Without search params, with mobile backlink
        $url = 'appwriteio://signin';

        $response = $this->client->call(
            Client::METHOD_POST,
            '/account/recovery',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'userId' => Id::unique(),
                'email' => $userEmail,
                'url' => $url,
            ]
        );

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userId']);

        $userId = $this->getUser()['$id'];

        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) use ($url, $userId) {
            $this->assertStringContainsString($url . '?userId=' . $userId, (string) ($email['html'] ?? ''));
        });

        $this->assertEquals('Password Reset for ' . $this->getProject()['name'], $lastEmail['subject']);

        $expectedUrl = $url . "?userId=" . $userId . "&secret=";

        $this->assertStringContainsString(\htmlspecialchars($expectedUrl, ENT_QUOTES, 'UTF-8'), (string) $lastEmail['html']);

        // Markup in the URL is escaped in the email
        $url = 'http://localhost/auth/signin\"></a><h1>INJECTED</h1>';

        $response = $this->client->call(
            Client::METHOD_POST,
            '/account/recovery',
            array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'userId' => Id::unique(),
                'email' => $userEmail,
                'url' => $url,
            ]
        );

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userId']);

        $userId = $this->getUser()['$id'];

        $lastEmail = $this->getLastEmailByAddress($userEmail, function ($email) {
            $this->assertStringContainsString('INJECTED&lt;/h1&gt;', (string) ($email['html'] ?? ''));
        });

        $this->assertEquals('Password Reset for ' . $this->getProject()['name'], $lastEmail['subject']);

        $this->assertStringNotContainsString('<h1>INJECTED</h1>', (string) $lastEmail['html']);
        $this->assertStringNotContainsString('signin\\">', (string) $lastEmail['html']);

        $expectedUrl = $url . '?userId=' . $userId . '&secret=';
        $this->assertStringContainsString(\htmlspecialchars($expectedUrl, ENT_QUOTES, 'UTF-8'), (string) $lastEmail['html']);

    }

    protected static array $cachedScheduleProjectData = [];

    protected function setupScheduleProjectData(): array
    {
        if (!empty(self::$cachedScheduleProjectData)) {
            return self::$cachedScheduleProjectData;
        }

        $teamId = Id::unique();
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => $teamId,
            'name' => 'Schedule Test Team',
        ]);
        $this->assertEquals(200, $team['headers']['status-code']);

        $project = null;
        for ($i = 0; $i < 3; $i++) {
            $project = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'projectId' => Id::unique(),
                'name' => 'Schedule Test Project',
                'teamId' => $team['body']['$id'] ?? $teamId,
                'region' => System::getEnv('_APP_REGION', 'default'),
            ]);
            if ($project['headers']['status-code'] === 201) {
                break;
            }
            \usleep(500000);
        }
        $this->assertEquals(201, $project['headers']['status-code']);

        $projectId = $project['body']['$id'];

        $key = $this->client->call(Client::METHOD_POST, '/projects/'.$projectId.'/keys', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'keyId' => Id::unique(),
            'name' => 'Schedule Test Key',
            'scopes' => [
                'functions.read',
                'functions.write',
                'executions.read',
                'executions.write',
                'messages.read',
                'messages.write',
            ],
        ]);

        $this->assertEquals(201, $key['headers']['status-code']);

        self::$cachedScheduleProjectData = [
            'projectId' => $projectId,
            'apiKey' => $key['body']['secret'],
        ];

        return self::$cachedScheduleProjectData;
    }

    private function scheduleReadHeaders(): array
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
        }

        return $headers;
    }

    public function testGetSchedule(): void
    {
        $data = $this->setupScheduleData();
        $id = $data['projectId'];
        $scheduleId = $data['scheduleId'];
        $client = $this->clientWithoutHandover();
        $headers = $this->scheduleReadHeaders();

        $response = $client->call(Client::METHOD_GET, "/projects/$id/schedules/$scheduleId", $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $body = $response['body'];
        $this->assertEqualsCanonicalizing([
            '$id', '$createdAt', '$updatedAt', 'resourceType', 'resourceId', 'resourceUpdatedAt',
            'projectId', 'schedule', 'interval', 'data', 'active', 'region',
        ], array_keys($body));
        $this->assertSame($scheduleId, $body['$id']);
        $this->assertSame($data['createdAt'], $body['$createdAt']);
        $this->assertSame($data['resourceUpdatedAt'], $body['resourceUpdatedAt']);
        $this->assertSame($id, $body['projectId']);
        $this->assertSame($data['functionId'], $body['resourceId']);
        $this->assertSame('function', $body['resourceType']);
        $this->assertSame('0 0 * * *', $body['schedule']);
        $this->assertSame(0, $body['interval']);
        $this->assertSame(['attempt' => 2, 'notify' => false], $body['data']);
        $this->assertTrue($body['active']);

        $response = $client->call(Client::METHOD_GET, "/projects/$id/schedules/" . Id::unique(), $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('schedule_not_found', $response['body']['type']);

        $response = $client->call(Client::METHOD_GET, '/projects/' . Id::unique() . "/schedules/$scheduleId", $headers);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // Only in the console's context, not in the project's own.
        $headers = \array_merge($headers, ['x-appwrite-project' => $id, 'x-appwrite-mode' => 'admin']);
        foreach (["/projects/$id/schedules/$scheduleId", "/projects/$id/schedules"] as $path) {
            $response = $client->call(Client::METHOD_GET, $path, $headers);
            $this->assertSame(401, $response['headers']['status-code'], $path);
            $this->assertSame('general_access_forbidden', $response['body']['type'], $path);
        }
    }

    public function testScheduleProjectIsolation(): void
    {
        $data = $this->setupScheduleData();
        $scheduleId = $data['scheduleId'];

        // Create a second project
        $team = $this->createTeamFixture(array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Isolation Test Team',
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);

        $otherProject = $this->client->call(Client::METHOD_POST, '/projects', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'projectId' => Id::unique(),
            'name' => 'Isolation Test Project',
            'teamId' => $team['body']['$id'],
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);

        $this->assertEquals(201, $otherProject['headers']['status-code']);
        $otherProjectId = $otherProject['body']['$id'];

        $client = $this->clientWithoutHandover();
        $headers = $this->scheduleReadHeaders();

        $response = $client->call(Client::METHOD_GET, "/projects/$otherProjectId/schedules/$scheduleId", $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('schedule_not_found', $response['body']['type']);

        $path = "/projects/$otherProjectId/schedules";
        $response = $client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotContains($scheduleId, array_column($response['body']['schedules'], '$id'));

        // A caller-supplied project filter must also respect the project in the path.
        $response = $client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [Query::equal('projectId', [$data['projectId']])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame([], $response['body']['schedules']);
        $this->assertSame(0, $response['body']['total']);

        $response = $client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => $scheduleId]))->toString()],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $response['body']['type']);
    }

    public function testListSchedulesWithoutProjectSequence(): void
    {
        $projectId = $this->setupScheduleProjectData()['projectId'];
        $resourceId = Id::unique();
        $scheduleId = Id::unique();
        $client = $this->clientWithoutHandover();
        $headers = $this->scheduleReadHeaders();
        $path = "/projects/$projectId/schedules";

        // The current create endpoint always supplies the project sequence.
        $this->withFactory(function ($factory) use ($scheduleId, $projectId, $resourceId): void {
            $factory->platform()->createDocument('schedules', new Document([
                '$id' => $scheduleId,
                'projectId' => $projectId,
                'resourceType' => 'function',
                'resourceId' => $resourceId,
                'resourceUpdatedAt' => DateTime::now(),
                'schedule' => '0 0 * * *',
                'active' => false,
                'region' => System::getEnv('_APP_REGION', 'default'),
            ]));
        });

        try {
            $response = $client->call(Client::METHOD_GET, "$path/$scheduleId", $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($scheduleId, $response['body']['$id']);

            $response = $client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::equal('resourceId', [$resourceId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(1, $response['body']['total']);
            $this->assertSame([$scheduleId], array_column($response['body']['schedules'], '$id'));

            $response = $client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::cursorAfter(new Document(['$id' => $scheduleId]))->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
        } finally {
            $this->withFactory(fn ($factory) => $factory->platform()->deleteDocument('schedules', $scheduleId));
        }
    }

    public function testListSchedules(): void
    {
        $data = $this->setupScheduleData();
        $id = $data['projectId'];
        $client = $this->clientWithoutHandover();
        $headers = $this->scheduleReadHeaders();

        /**
         * Test for SUCCESS
         */
        $response = $client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['schedules']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($response['body']['schedules']));

        // Verify schedule structure
        $schedule = $response['body']['schedules'][0];
        $this->assertArrayHasKey('$id', $schedule);
        $this->assertArrayHasKey('$createdAt', $schedule);
        $this->assertArrayHasKey('$updatedAt', $schedule);
        $this->assertArrayHasKey('resourceType', $schedule);
        $this->assertArrayHasKey('resourceId', $schedule);
        $this->assertArrayHasKey('projectId', $schedule);
        $this->assertArrayHasKey('schedule', $schedule);
        $this->assertArrayHasKey('data', $schedule);
        $this->assertArrayHasKey('active', $schedule);
        $this->assertArrayHasKey('region', $schedule);

        /** Filter by resourceType */
        $response = $client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'queries' => [Query::equal('resourceType', ['function'])->toString()],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);

        foreach ($response['body']['schedules'] as $schedule) {
            $this->assertEquals('function', $schedule['resourceType']);
        }

        $response = $client->call(Client::METHOD_GET, "/projects/$id/schedules", $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => $data['scheduleId']]))->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotContains($data['scheduleId'], array_column($response['body']['schedules'], '$id'));

        $response = $client->call(Client::METHOD_GET, "/projects/$id/schedules", $headers, [
            'queries' => [Query::equal('resourceId', [$data['functionId']])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $byId = array_column($response['body']['schedules'], null, '$id');
        $this->assertArrayHasKey($data['scheduleId'], $byId);
        $this->assertSame($data['resourceUpdatedAt'], $byId[$data['scheduleId']]['resourceUpdatedAt']);
        $this->assertSame(['attempt' => 2, 'notify' => false], $byId[$data['scheduleId']]['data']);

        /** Filter by active status */
        $response = $client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'queries' => [Query::equal('active', [true])->toString()],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        foreach ($response['body']['schedules'] as $schedule) {
            $this->assertTrue($schedule['active']);
        }

        /** List with total disabled */
        $response = $client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'total' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertIsArray($response['body']['schedules']);

        /**
         * Test for FAILURE
         */
        $response = $client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'queries' => [Query::equal('nonexistent', ['value'])->toString()],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    protected static array $cachedScheduleData = [];

    protected function setupScheduleData(): array
    {
        if (!empty(self::$cachedScheduleData)) {
            return self::$cachedScheduleData;
        }

        $data = $this->setupScheduleProjectData();
        $id = $data['projectId'];
        $apiKey = $data['apiKey'];

        $function = $this->client->call(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $apiKey,
        ], [
            'functionId' => Id::unique(),
            'name' => 'Test Schedule Function',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'execute' => ['any'],
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'function',
            'resourceId' => $functionId,
            'schedule' => '0 0 * * *',
            'data' => json_encode(['attempt' => 2, 'notify' => false]),
            'active' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        self::$cachedScheduleData = array_merge($data, [
            'scheduleId' => $response['body']['$id'],
            'createdAt' => $response['body']['$createdAt'],
            'resourceUpdatedAt' => $response['body']['resourceUpdatedAt'],
            'functionId' => $functionId,
        ]);

        return self::$cachedScheduleData;
    }

    public function testCreateSchedule(): void
    {
        $data = $this->setupScheduleProjectData();
        $id = $data['projectId'];
        $apiKey = $data['apiKey'];

        /**
         * Test for SUCCESS
         */
        $function = $this->client->call(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $id,
            'x-appwrite-key' => $apiKey,
        ], [
            'functionId' => Id::unique(),
            'name' => 'Test Schedule Function',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'execute' => ['any'],
        ]);

        $this->assertEquals(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'function',
            'resourceId' => $functionId,
            'schedule' => '0 0 * * *',
            'active' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['$createdAt']);
        $this->assertNotEmpty($response['body']['$updatedAt']);
        $this->assertEquals('function', $response['body']['resourceType']);
        $this->assertEquals($functionId, $response['body']['resourceId']);
        $this->assertNotEmpty($response['body']['resourceUpdatedAt']);
        $this->assertNotEmpty($response['body']['projectId']);
        $this->assertEquals('0 0 * * *', $response['body']['schedule']);
        $this->assertArrayHasKey('data', $response['body']);
        $this->assertTrue($response['body']['active']);
        $this->assertNotEmpty($response['body']['region']);

        // Create with data
        $scheduleData = ['key' => 'value'];
        $responseWithData = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'function',
            'resourceId' => $functionId,
            'schedule' => '0 12 * * *',
            'active' => true,
            'data' => json_encode($scheduleData),
        ]);

        $this->assertEquals(201, $responseWithData['headers']['status-code']);
        $this->assertEquals($scheduleData, $responseWithData['body']['data']);

        /**
         * Test for FAILURE
         */

        // Resource not found
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'function',
            'resourceId' => Id::unique(),
            'schedule' => '0 0 * * *',
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);

        // Invalid resource type
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'invalid',
            'resourceId' => Id::unique(),
            'schedule' => '0 0 * * *',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Invalid cron
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'function',
            'resourceId' => Id::unique(),
            'schedule' => 'not-a-cron',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Missing resourceType
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceId' => Id::unique(),
            'schedule' => '0 0 * * *',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Missing resourceId
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'function',
            'schedule' => '0 0 * * *',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Missing schedule and interval
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'resourceType' => 'function',
            'resourceId' => $functionId,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testCreateIntervalSchedule(): void
    {
        $data = $this->setupScheduleData();
        $id = $data['projectId'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', $headers, [
            'resourceType' => 'function',
            'resourceId' => $data['functionId'],
            'interval' => 60,
            'active' => true,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame(60, $response['body']['interval']);
        $this->assertSame('', $response['body']['schedule']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', $headers, [
            'resourceType' => 'function',
            'resourceId' => $data['functionId'],
            'schedule' => '0 0 * * *',
            'interval' => 60,
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', $headers, [
            'resourceType' => 'execution',
            'resourceId' => ID::unique(),
            'interval' => 60,
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/projects/'.$id.'/schedules', $headers, [
            'resourceType' => 'function',
            'resourceId' => $data['functionId'],
            'interval' => -5,
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }
}
