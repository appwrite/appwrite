<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;

final class DBTest extends HealthBase
{
    public function testDBSuccess(): void
    {
        $headers = $this->healthHeaders();
        $guest = $this->client->call(Client::METHOD_GET, '/health/db', $headers);
        $this->assertSame(401, $guest['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $guest['body']['type']);

        $response = $this->callGet('/health/db');
        $this->assertEquals(200, $response['headers']['status-code']);
        $statuses = $response['body']['statuses'];
        $this->assertSame(2, $response['body']['total']);
        $this->assertSame(['Console.DB (console)', 'Projects.DB (database_db_main)'], array_column($statuses, 'name'));
        foreach ($statuses as $status) {
            $this->assertIsInt($status['ping']);
            $this->assertGreaterThanOrEqual(0, $status['ping']);
            $this->assertSame('pass', $status['status']);
        }
    }
}
