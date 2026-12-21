<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;
use Utopia\System\System;

final class HTTPTest extends HealthBase
{
    public function testHTTPSuccess(): void
    {
        $headers = $this->healthHeaders();

        // The container probe calls the public version endpoint without a project.
        $version = $this->client->call(Client::METHOD_GET, '/health/version');
        $this->assertSame(200, $version['headers']['status-code']);
        $this->assertSame(['version' => APP_VERSION_STABLE], $version['body']);

        $guest = $this->client->call(Client::METHOD_GET, '/health', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health');
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame([
            'name' => 'http',
            'ping' => 0,
            'status' => 'pass',
        ], $response['body']);
    }

    public function testGetGeo(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/geo', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/geo');
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['name', 'ping', 'status'], array_keys($response['body']));
        $this->assertSame('geo', $response['body']['name']);
        $this->assertSame('pass', $response['body']['status']);
        $this->assertIsInt($response['body']['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['ping']);
    }

    public function testGetUsage(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/usage', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        // The API can start before the usage schema is ready.
        $this->assertEventually(function () {
            $response = $this->callGet('/health/usage');
            $this->assertSame(200, $response['headers']['status-code']);
            $name = System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled'
                ? 'Usage.ClickHouse (disabled)'
                : 'Usage.ClickHouse';
            $this->assertSame(1, $response['body']['total']);
            $this->assertSame([['name' => $name, 'ping' => 0, 'status' => 'pass']], $response['body']['statuses']);
        }, 60_000, 500);
    }
}
