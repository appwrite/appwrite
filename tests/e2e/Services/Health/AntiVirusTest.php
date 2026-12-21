<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;
use Utopia\System\System;

final class AntiVirusTest extends HealthBase
{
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
            $this->assertContains($response['body']['status'], ['pass', 'fail']);
        }
        $this->assertIsString($response['body']['status']);
        $this->assertIsString($response['body']['version']);
    }
}
