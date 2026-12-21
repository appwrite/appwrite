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
        $this->assertCount($response['body']['total'], $statuses);
        $this->assertGreaterThanOrEqual(2, count($statuses));
        $this->assertSame('Console.DB (console)', $statuses[0]['name']);
        foreach ($statuses as $index => $status) {
            if ($index > 0) {
                $this->assertStringStartsWith('Projects.DB (database_', $status['name']);
            }
            $this->assertIsInt($status['ping']);
            $this->assertGreaterThanOrEqual(0, $status['ping']);
            $this->assertSame('pass', $status['status']);
        }
    }
}
