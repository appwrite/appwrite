<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Console;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;

final class ConsoleCustomClientTest extends Scope
{
    use ConsoleBase;
    use ProjectCustom;
    use SideClient;

    public function testGetVariables(): void
    {
        /**
         * Test for FAILURE
         */
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $headers = $this->consoleReadHeaders($headers);
        $response = $this->client->call(Client::METHOD_GET, '/console/variables', $headers);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_access_forbidden', $response['body']['type']);
    }
}
