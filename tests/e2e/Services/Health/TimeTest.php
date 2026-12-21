<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;

final class TimeTest extends HealthBase
{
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
