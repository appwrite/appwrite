<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Errors;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;

final class ErrorsCustomServerTest extends Scope
{
    use ErrorsBase;
    use ProjectCustom;
    use SideServer;

    public function getHeaders(): array
    {
        return ['x-appwrite-key' => $this->getNewKey(['errors.write'])];
    }

    public function testCreateEventWithoutScope(): void
    {
        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['errors.read']),
        ], [
            'message' => 'a',
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
    }
}
