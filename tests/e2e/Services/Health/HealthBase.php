<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;
use Utopia\System\System;

trait HealthBase
{
    protected function getProjectId(): string
    {
        return $this->getProject()['$id'];
    }

    protected function healthHeaders(): array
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

    protected function callGet(string $path, array $query = []): array
    {
        return $this->client->call(Client::METHOD_GET, $path, \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProjectId(),
        ], $this->getHeaders()), $query);
    }

    public function testAntiVirus(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/anti-virus', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/anti-virus');
        $this->assertEquals(200, $response['headers']['status-code']);
        if (System::getEnv('_APP_STORAGE_ANTIVIRUS') === 'disabled') {
            $this->assertSame('disabled', $response['body']['status']);
            $this->assertSame('', $response['body']['version']);
        } else {
            $this->assertSame('pass', $response['body']['status']);
            $this->assertStringStartsWith('ClamAV', $response['body']['version']);
        }
        $this->assertIsString($response['body']['status']);
        $this->assertIsString($response['body']['version']);
    }

    public function testCacheSuccess(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/cache', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/cache');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $this->assertCount(1, $response['body']['statuses']);
        $this->assertSame('Cache', $response['body']['statuses'][0]['name']);
        $this->assertIsInt($response['body']['statuses'][0]['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['statuses'][0]['ping']);
        $this->assertEquals('pass', $response['body']['statuses'][0]['status']);
    }

    public function testCertificateValidity(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/certificate', $headers, ['domain' => 'appwrite.io']);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $this->assertCertificate('www.google.com', '/CN=www.google.com', 'www.google.com');
        $this->assertCertificate('appwrite.io', '/CN=appwrite.io', 'appwrite.io');

        $response = $this->callGet('/health/certificate', ['domain' => 'https://google.com']);
        $this->assertEquals(200, $response['headers']['status-code']);

        $this->assertCertificateFailure('localhost', 400);
        $this->assertCertificateFailure('doesnotexist.com', 400);
        $this->assertCertificateFailure('www.google.com/usr/src/local', 400);
        $this->assertCertificateFailure('', 400);

        $response = $this->callGet('/health/certificate');
        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCertificateRefusesHostThatDoesNotResolve(): void
    {
        $response = $this->callGet('/health/certificate', ['domain' => 'doesnotexist.com']);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
        $this->assertStringContainsString('does not resolve', (string) $response['body']['message']);
        $this->assertStringNotContainsString('php_network', (string) $response['body']['message']);
    }

    private function assertCertificate(string $domain, string $expectedName, string $expectedSN): void
    {
        $response = $this->callGet('/health/certificate', ['domain' => $domain]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($expectedName, $response['body']['name']);
        $this->assertEquals($expectedSN, $response['body']['subjectSN']);
        $this->assertIsString($response['body']['issuerOrganisation']);
        $this->assertNotSame('', $response['body']['issuerOrganisation']);
        $this->assertIsInt($response['body']['validFrom']);
        $this->assertIsInt($response['body']['validTo']);
    }

    private function assertCertificateFailure(string $domain, int $status): void
    {
        $response = $this->callGet('/health/certificate', ['domain' => $domain]);
        $this->assertEquals($status, $response['headers']['status-code']);
    }

    public function testDBSuccess(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/db', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/db');
        $this->assertEquals(200, $response['headers']['status-code']);
        $statuses = $response['body']['statuses'];
        $this->assertSame(\count($statuses), $response['body']['total']);
        $this->assertGreaterThanOrEqual(2, $response['body']['total']);
        $names = \array_column($statuses, 'name');
        $this->assertContains('Console.DB (console)', $names);
        $this->assertNotEmpty(\array_filter($names, static fn (string $name): bool => \str_starts_with($name, 'Projects.DB (')));
        foreach ($statuses as $status) {
            $this->assertIsInt($status['ping']);
            $this->assertGreaterThanOrEqual(0, $status['ping']);
            $this->assertSame('pass', $status['status']);
        }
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

    public function testGetFailedJobs(): void
    {
        $name = System::getEnv('_APP_VIDEOS_QUEUE_NAME', 'v1-videos');
        $path = '/health/queue/failed/' . rawurlencode($name);
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet($path);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['size']);

        $response = $this->callGet($path, ['threshold' => 0]);
        $this->assertSame(503, $response['headers']['status-code']);
        $this->assertSame('health_queue_size_exceeded', $response['body']['type']);
        $this->assertSame('Queue failed jobs threshold hit. Current value is 0 and threshold is 0.', $response['body']['message']);

        $response = $this->callGet($path, ['threshold' => 'many']);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        // Queue dispatch compares names exactly, including case.
        $other = strtoupper($name) === $name ? strtolower($name) : strtoupper($name);
        if ($other !== $name) {
            $response = $this->callGet('/health/queue/failed/' . rawurlencode($other));
            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
        }

        $guest = $this->client->call(Client::METHOD_GET, '/health/queue/videos', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);

        $response = $this->callGet('/health/queue/videos');
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['size']);

        $response = $this->callGet('/health/queue/videos', ['threshold' => 0]);
        $this->assertSame(503, $response['headers']['status-code']);
        $this->assertSame('health_queue_size_exceeded', $response['body']['type']);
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

    public function testPubSubSuccess(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/pubsub', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/pubsub');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $this->assertCount(1, $response['body']['statuses']);
        $this->assertSame('PubSub (pubsub)', $response['body']['statuses'][0]['name']);
        $this->assertIsInt($response['body']['statuses'][0]['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['statuses'][0]['ping']);
        $this->assertEquals('pass', $response['body']['statuses'][0]['status']);
    }

    public function testStorageLocal(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/storage/local', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/storage/local');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('pass', $response['body']['status']);
        $this->assertIsInt($response['body']['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['ping']);
    }

    public function testStorage(): void
    {
        $response = $this->callGet('/health/storage');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('pass', $response['body']['status']);
        $this->assertIsInt($response['body']['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['ping']);
    }

    public function testTimeSuccess(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/time', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/time');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(['remoteTime', 'localTime', 'diff'], array_keys($response['body']));
        $this->assertIsInt($response['body']['remoteTime']);
        $this->assertIsInt($response['body']['localTime']);
        $this->assertNotEmpty($response['body']['remoteTime']);
        $this->assertNotEmpty($response['body']['localTime']);
        $this->assertIsInt($response['body']['diff']);
        $this->assertLessThan(10, $response['body']['diff']);
        $this->assertEqualsWithDelta($response['body']['remoteTime'] - $response['body']['localTime'], $response['body']['diff'], 1);
    }
}
