<?php

namespace Tests\E2E\Services\Projects\Schedules;

use Tests\E2E\Client;
use Utopia\Database\Id;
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

    public function testGetSchedule(): void
    {
        $data = $this->setupScheduleData();
        $id = $data['projectId'];
        $scheduleId = $data['scheduleId'];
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

        $response = $this->client->call(Client::METHOD_GET, "/projects/$id/schedules/$scheduleId", $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $body = $response['body'];
        $this->assertEqualsCanonicalizing([
            '$id', '$createdAt', '$updatedAt', 'resourceType', 'resourceId', 'resourceUpdatedAt',
            'projectId', 'schedule', 'interval', 'data', 'active', 'region',
        ], array_keys($body));
        $this->assertSame($scheduleId, $body['$id']);
        $this->assertSame($id, $body['projectId']);
        $this->assertSame($data['functionId'], $body['resourceId']);
        $this->assertSame('function', $body['resourceType']);
        $this->assertSame('0 0 * * *', $body['schedule']);
        $this->assertSame(0, $body['interval']);
        $this->assertSame([], $body['data']);
        $this->assertTrue($body['active']);

        $response = $this->client->call(Client::METHOD_GET, "/projects/$id/schedules/" . Id::unique(), $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('schedule_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/projects/' . Id::unique() . "/schedules/$scheduleId", $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('project_not_found', $response['body']['type']);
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

        $response = $this->client->call(Client::METHOD_GET, "/projects/$otherProjectId/schedules/$scheduleId", $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('schedule_not_found', $response['body']['type']);

        if ($rust !== '') {
            $this->client->setEndpoint($this->endpoint);
        }

        // List should not include schedules from other projects
        $response = $this->client->call(Client::METHOD_GET, '/projects/'.$otherProjectId.'/schedules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);

        $scheduleIds = array_column($response['body']['schedules'], '$id');
        $this->assertNotContains($scheduleId, $scheduleIds);
    }
}
