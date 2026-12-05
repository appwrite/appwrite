<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Messaging\Adapter;

use Appwrite\Utopia\Messaging\Messages\Webhook as WebhookMessage;
use PHPUnit\Framework\TestCase;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;

final class WebhookTest extends TestCase
{
    public function testPostsExpectedBodyShape(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $payload = [
            'subject' => 'Hello',
            'body' => 'World',
            'recipient' => 'ops@example.test',
            'metadata' => ['foo' => 'bar'],
        ];

        $message = new WebhookMessage(
            urls: ['https://hooks.example.test/notify'],
            payload: $payload,
        );

        $result = $adapter->send($message);

        $this->assertSame(1, $result['deliveredTo']);
        $this->assertCount(1, $adapter->captured);

        $request = $adapter->captured[0];
        $this->assertSame('POST', $request['method']);
        $this->assertSame('https://hooks.example.test/notify', $request['url']);

        $sent = \json_decode($request['body'], true);
        $this->assertSame($payload, $sent);

        $headerLine = \implode("\n", $request['headers']);
        $this->assertStringContainsString('Content-Type: application/json', $headerLine);
        $this->assertStringContainsString('X-Appwrite-Webhook-Timestamp:', $headerLine);
    }

    public function testSigningSecretProducesHmacSha256Signature(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $payload = ['subject' => 'Signed', 'body' => 'B'];
        $secret = 'super-secret';

        $message = new WebhookMessage(
            urls: ['https://hooks.example.test/signed'],
            payload: $payload,
            signingSecret: $secret,
        );

        $adapter->send($message);

        $headers = $adapter->captured[0]['headers'];
        $body = $adapter->captured[0]['body'];

        $timestamp = null;
        $signature = null;
        foreach ($headers as $header) {
            if (\str_starts_with($header, 'X-Appwrite-Webhook-Timestamp: ')) {
                $timestamp = \substr($header, \strlen('X-Appwrite-Webhook-Timestamp: '));
            } elseif (\str_starts_with($header, 'X-Appwrite-Webhook-Signature: ')) {
                $signature = \substr($header, \strlen('X-Appwrite-Webhook-Signature: '));
            }
        }

        $this->assertNotNull($timestamp, 'timestamp header must be present');
        $this->assertNotNull($signature, 'signature header must be present when secret is set');
        $this->assertStringStartsWith('sha256=', $signature);

        $expected = 'sha256=' . \hash_hmac('sha256', $timestamp . '.' . $body, $secret);
        $this->assertSame($expected, $signature);
    }

    public function testSigningSecretAlsoSendsTheProjectWebhookSignatures(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $secret = 'super-secret';

        $adapter->send(new WebhookMessage(
            urls: ['https://hooks.example.test/a', 'https://hooks.example.test/b'],
            payload: ['subject' => 'Signed'],
            signingSecret: $secret,
            deliveryId: 'alert-1',
        ));

        $this->assertCount(2, $adapter->captured);
        $seen = [];
        foreach ($adapter->captured as $request) {
            $headers = [];
            foreach ($request['headers'] as $header) {
                [$name, $value] = \explode(': ', $header, 2);
                $headers[$name] = $value;
            }

            $this->assertSame('alert-1', $headers['X-Appwrite-Webhook-Delivery-Id'] ?? null);
            $timestamp = $headers['X-Appwrite-Webhook-Timestamp'];

            // The legacy header is unchanged
            $this->assertSame('sha256=' . \hash_hmac('sha256', $timestamp . '.' . $request['body'], $secret), $headers['X-Appwrite-Webhook-Signature']);

            $signed = 'alert-1.' . $timestamp . '.' . $request['url'] . '.' . $request['body'];
            foreach (['SHA256' => 'sha256', 'SHA384' => 'sha384', 'SHA512' => 'sha512', 'SHA3-512' => 'sha3-512'] as $suffix => $algorithm) {
                $this->assertSame(
                    \base64_encode(\hash_hmac($algorithm, $signed, $secret, true)),
                    $headers['X-Appwrite-Webhook-Signature-' . $suffix] ?? null,
                    $suffix,
                );
            }
            $seen[] = $headers['X-Appwrite-Webhook-Signature-SHA256'];
        }

        // Each URL gets signatures of its own
        $this->assertNotSame($seen[0], $seen[1]);
    }

    public function testDeliveryIdIsGeneratedWhenNotGiven(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $adapter->send(new WebhookMessage(urls: ['https://hooks.example.test/x'], payload: []));

        $headerLine = \implode("\n", $adapter->captured[0]['headers']);
        $this->assertMatchesRegularExpression('/X-Appwrite-Webhook-Delivery-Id: [0-9a-f]{32}/', $headerLine);
    }

    public function testNoSecretLeavesPayloadUnsigned(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $message = new WebhookMessage(
            urls: ['https://hooks.example.test/unsigned'],
            payload: ['x' => 1],
            signingSecret: null,
        );

        $adapter->send($message);

        $headerLine = \implode("\n", $adapter->captured[0]['headers']);
        $this->assertStringNotContainsString('X-Appwrite-Webhook-Signature', $headerLine);
    }

    public function testEmptySecretIsTreatedAsUnsigned(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $message = new WebhookMessage(
            urls: ['https://hooks.example.test/empty-secret'],
            payload: ['x' => 1],
            signingSecret: '',
        );

        $adapter->send($message);

        $headerLine = \implode("\n", $adapter->captured[0]['headers']);
        $this->assertStringNotContainsString('X-Appwrite-Webhook-Signature', $headerLine);
    }

    public function testTwoXxIsSuccess(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $adapter->response = ['statusCode' => 204, 'response' => '', 'error' => null];
        $message = new WebhookMessage(urls: ['https://hooks.example.test/ok'], payload: []);

        $result = $adapter->send($message);

        $this->assertSame(1, $result['deliveredTo']);
    }

    public function testNonTwoXxSurfacesError(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $adapter->response = ['statusCode' => 503, 'response' => 'Server', 'error' => null];
        $message = new WebhookMessage(urls: ['https://hooks.example.test/fail'], payload: []);

        $result = $adapter->send($message);

        $this->assertSame(0, $result['deliveredTo']);
        $error = $result['results'][0]['error'] ?? null;
        $this->assertSame('HTTP 503', $error);
    }

    public function testCurlErrorSurfacesAsResultError(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $adapter->response = ['statusCode' => 0, 'response' => null, 'error' => 'connection refused'];
        $message = new WebhookMessage(urls: ['https://hooks.example.test/down'], payload: []);

        $result = $adapter->send($message);

        $this->assertSame(0, $result['deliveredTo']);
        $this->assertSame('connection refused', $result['results'][0]['error']);
    }

    public function testCustomHeadersForwarded(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $message = new WebhookMessage(
            urls: ['https://hooks.example.test/with-headers'],
            payload: [],
            headers: ['X-Custom' => 'value'],
        );

        $adapter->send($message);

        $headerLine = \implode("\n", $adapter->captured[0]['headers']);
        $this->assertStringContainsString('X-Custom: value', $headerLine);
    }

    public function testRejectsForeignMessageType(): void
    {
        $adapter = new CapturingWebhook(new Client(new CurlAdapter()));
        $this->expectException(\Exception::class);
        $this->expectExceptionMessage('Invalid message type.');

        $adapter->send(new \Appwrite\Utopia\Messaging\Messages\Console(
            recipients: [[
                'address' => 'u',
                'resourceType' => RESOURCE_TYPE_USERS,
                'resourceId' => 'u',
                'resourceInternalId' => 'u-internal',
                'parentResourceType' => RESOURCE_TYPE_PROJECTS,
                'parentResourceId' => 'project',
                'parentResourceInternalId' => 'project-internal',
            ]],
            title: 't',
            body: 'b',
        ));
    }
}
