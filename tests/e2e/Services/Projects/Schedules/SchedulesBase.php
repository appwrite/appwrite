<?php

namespace Tests\E2E\Services\Projects\Schedules;

use Tests\E2E\Client;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\System\System;

trait SchedulesBase
{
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
            $this->client->setEndpoint($rust);
            $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
            $headers['x-appwrite-fallback'] = '1';
        }

        return $headers;
    }

    public function testGetSchedule(): void
    {
        $data = $this->setupScheduleData();
        $id = $data['projectId'];
        $scheduleId = $data['scheduleId'];
        $headers = $this->scheduleReadHeaders();

        $response = $this->client->call(Client::METHOD_GET, "/projects/$id/schedules/$scheduleId", $headers);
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

        $response = $this->client->call(Client::METHOD_GET, "/projects/$id/schedules/" . Id::unique(), $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('schedule_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . Id::unique() . "/schedules/$scheduleId", $headers);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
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

        $headers = $this->scheduleReadHeaders();

        $response = $this->client->call(Client::METHOD_GET, "/projects/$otherProjectId/schedules/$scheduleId", $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('schedule_not_found', $response['body']['type']);

        $path = "/projects/$otherProjectId/schedules";
        $response = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotContains($scheduleId, array_column($response['body']['schedules'], '$id'));

        // A caller-supplied project filter must also respect the project in the path.
        $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [Query::equal('projectId', [$data['projectId']])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame([], $response['body']['schedules']);
        $this->assertSame(0, $response['body']['total']);

        $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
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
            $response = $this->client->call(Client::METHOD_GET, "$path/$scheduleId", $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($scheduleId, $response['body']['$id']);

            $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::equal('resourceId', [$resourceId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(1, $response['body']['total']);
            $this->assertSame([$scheduleId], array_column($response['body']['schedules'], '$id'));

            $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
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
        $headers = $this->scheduleReadHeaders();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, []);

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
        $response = $this->client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'queries' => [Query::equal('resourceType', ['function'])->toString()],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);

        foreach ($response['body']['schedules'] as $schedule) {
            $this->assertEquals('function', $schedule['resourceType']);
        }

        $response = $this->client->call(Client::METHOD_GET, "/projects/$id/schedules", $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => $data['scheduleId']]))->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotContains($data['scheduleId'], array_column($response['body']['schedules'], '$id'));

        $response = $this->client->call(Client::METHOD_GET, "/projects/$id/schedules", $headers, [
            'queries' => [Query::equal('resourceId', [$data['functionId']])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $byId = array_column($response['body']['schedules'], null, '$id');
        $this->assertArrayHasKey($data['scheduleId'], $byId);
        $this->assertSame($data['resourceUpdatedAt'], $byId[$data['scheduleId']]['resourceUpdatedAt']);
        $this->assertSame(['attempt' => 2, 'notify' => false], $byId[$data['scheduleId']]['data']);

        /** Filter by active status */
        $response = $this->client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'queries' => [Query::equal('active', [true])->toString()],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        foreach ($response['body']['schedules'] as $schedule) {
            $this->assertTrue($schedule['active']);
        }

        /** List with total disabled */
        $response = $this->client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'total' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertIsArray($response['body']['schedules']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/projects/'.$id.'/schedules', $headers, [
            'queries' => [Query::equal('nonexistent', ['value'])->toString()],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }
}
