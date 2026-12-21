<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;
use Utopia\System\System;

final class HTTPTest extends HealthBase
{
    private function healthHeaders(): array
    {
        // Create the project on the normal endpoint before exercising the Health module directly.
        $projectId = $this->getProjectId();
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $this->client->setEndpoint($rust);
            $this->client->addHeader('host', (string) \parse_url($this->endpoint, PHP_URL_HOST));
            // A declined request must fail here instead of being served by the PHP fallback.
            $this->client->addHeader('x-appwrite-fallback', '1');
        }

        return ['x-appwrite-project' => $projectId];
    }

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
}
