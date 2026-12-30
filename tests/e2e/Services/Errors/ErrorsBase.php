<?php

namespace Tests\E2E\Services\Errors;

use Tests\E2E\Client;

trait ErrorsBase
{
    public function testCreateEvent(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, [
            'message' => 'x is undefined',
            'level' => 'warning',
            'release' => 'web@1.2.0',
            'exception' => ['values' => [[
                'type' => 'TypeError',
                'value' => 'x is undefined',
                'stacktrace' => ['frames' => [['filename' => 'app.js', 'function' => 'render', 'lineno' => 42, 'in_app' => true]]],
            ]]],
            'tags' => ['runtime' => 'browser'],
        ]);
        $this->assertSame(202, $response['headers']['status-code']);
        $this->assertSame(32, \strlen($response['body']['$id']));
        $this->assertTrue(\ctype_xdigit($response['body']['$id']));

        $id = 'FC6D8C0C-43FC-4630-AD85-' . \strtoupper(\bin2hex(\random_bytes(6)));
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, [
            'eventId' => $id,
            'message' => 'retried',
        ]);
        $this->assertSame(202, $response['headers']['status-code']);
        $this->assertSame(\strtolower(\str_replace('-', '', $id)), $response['body']['$id']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, []);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, [
            'eventId' => 'not-an-id',
            'message' => 'a',
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, [
            'message' => 'a',
            'level' => 'loud',
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, [
            'message' => 'a',
            'extra' => ['blob' => \str_repeat('x', 300 * 1024)],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('errors_event_too_large', $response['body']['type']);
    }
}
