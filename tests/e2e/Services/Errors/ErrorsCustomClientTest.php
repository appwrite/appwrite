<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Errors;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;

final class ErrorsCustomClientTest extends Scope
{
    use ErrorsBase;
    use ProjectCustom;
    use SideClient;

    public function testCreateGuestEvent(): void
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'message' => 'Script failed before sign-in',
            'user' => ['ip_address' => '{{auto}}'],
        ]);
        $this->assertSame(202, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
    }
}
