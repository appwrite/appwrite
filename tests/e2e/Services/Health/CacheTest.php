<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;

final class CacheTest extends HealthBase
{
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
}
