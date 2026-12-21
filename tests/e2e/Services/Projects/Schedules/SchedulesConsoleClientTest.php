<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Projects\Schedules;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectConsole;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Services\Projects\ProjectDatabase;
use Utopia\Database\Id;
use Utopia\System\System;

final class SchedulesConsoleClientTest extends Scope
{
    use ProjectConsole;
    use ProjectDatabase;
    use SchedulesBase;
    use SideClient;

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
