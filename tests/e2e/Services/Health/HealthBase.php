<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;

trait HealthBase
{
    protected function getProjectId(): string
    {
        return $this->getProject()['$id'];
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
        $response = $this->callGet('/health/anti-virus');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['status']);
        $this->assertIsString($response['body']['status']);
        $this->assertIsString($response['body']['version']);
    }

    public function testCacheSuccess(): void
    {
        $response = $this->callGet('/health/cache');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['statuses']);
        $this->assertIsInt($response['body']['statuses'][0]['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['statuses'][0]['ping']);
        $this->assertEquals('pass', $response['body']['statuses'][0]['status']);
    }

    public function testCertificateValidity(): void
    {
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
        $this->assertContains($response['body']['issuerOrganisation'], ["Let's Encrypt", 'Google Trust Services']);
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
        $response = $this->callGet('/health/db');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['statuses']);
        $this->assertIsInt($response['body']['statuses'][0]['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['statuses'][0]['ping']);
        $this->assertEquals('pass', $response['body']['statuses'][0]['status']);
    }

    public function testHTTPSuccess(): void
    {
        $response = $this->callGet('/health');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('pass', $response['body']['status']);
        $this->assertIsInt($response['body']['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['ping']);
    }

    public function testPubSubSuccess(): void
    {
        $response = $this->callGet('/health/pubsub');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['statuses']);
        $this->assertIsInt($response['body']['statuses'][0]['ping']);
        $this->assertGreaterThanOrEqual(0, $response['body']['statuses'][0]['ping']);
        $this->assertEquals('pass', $response['body']['statuses'][0]['status']);
    }

    public function testStorageLocal(): void
    {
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
        $response = $this->callGet('/health/time');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['remoteTime']);
        $this->assertIsInt($response['body']['localTime']);
        $this->assertNotEmpty($response['body']['remoteTime']);
        $this->assertNotEmpty($response['body']['localTime']);
        $this->assertLessThan(10, $response['body']['diff']);
    }
}
