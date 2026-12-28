<?php

declare(strict_types=1);

namespace Tests\E2E\General;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Utopia\System\System;

final class PingTest extends Scope
{
    use ProjectCustom;
    use SideClient;

    public function testPing()
    {
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $headers = ['x-appwrite-project' => $this->getProject()['$id']];
            $this->client->addHeader('host', (string) \parse_url($this->endpoint, PHP_URL_HOST));
            // A declined request must fail here instead of being served by the PHP fallback.
            $this->client->addHeader('x-appwrite-fallback', '1');

            $this->client->setEndpoint($rust);
            $first = $this->client->call(Client::METHOD_GET, '/ping', $headers);
            $this->assertSame(405, $first['headers']['status-code']);
            $this->assertSame('general_not_implemented', $first['body']['type']);

            // PHP records the first ping. Rust serves the rest.
            $this->client->setEndpoint($this->endpoint);
            $recorded = $this->client->call(Client::METHOD_GET, '/ping', $headers);
            $this->assertSame(200, $recorded['headers']['status-code']);
            $this->client->setEndpoint($rust);
        }

        /**
         * Test for SUCCESS
         */
        // Without user session
        $response = $this->client->call(Client::METHOD_GET, '/ping', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Pong!', $response['body']);

        // With user session
        $response = $this->client->call(Client::METHOD_GET, '/ping', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Pong!', $response['body']);

        // With API key
        $response = $this->client->call(Client::METHOD_GET, '/ping', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Pong!', $response['body']);

        /**
         * Test for FAILURE
         */
        // Fake project ID
        $response = $this->client->call(Client::METHOD_GET, '/ping', \array_merge([
            'x-appwrite-project' => 'fake-project-id',
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertNotContains('Pong!', $response['body']);
    }
}
