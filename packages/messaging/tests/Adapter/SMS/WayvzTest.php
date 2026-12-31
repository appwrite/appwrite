<?php

declare(strict_types=1);

namespace Utopia\Messaging\Tests\Adapter\SMS;

use PHPUnit\Framework\TestCase;
use Utopia\Messaging\Adapter\SMS\Wayvz;
use Utopia\Messaging\Messages\SMS;

final class WayvzTest extends TestCase
{
    public function testSendsEveryRecipientAsADestinationOfOneMessage(): void
    {
        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8', from: 'Appwrite');
        $stub->stubResponses[] = ['statusCode' => 202, 'response' => ['bulkId' => 'bulk-1', 'messages' => [
            ['messageId' => 'msg-1', 'to' => '971501234567', 'status' => ['groupId' => 1, 'groupName' => 'PENDING']],
            ['messageId' => 'msg-2', 'to' => '96170123456', 'status' => ['groupId' => 1, 'groupName' => 'PENDING']],
        ]]];

        $response = $stub->send(new SMS(
            to: ['+971501234567', '+96170123456'],
            content: 'Your code is 123456',
            from: 'Ignored',
        ));

        $this->assertCount(1, $stub->capturedRequests);
        $request = $stub->capturedRequests[0];
        $this->assertSame('POST', $request['method']);
        $this->assertSame('https://api.wayvzgroup.com/v1/messages', $request['url']);
        $this->assertContains('Authorization: Bearer sk_test_Ab3xKq9mP2wR5tY8', $request['headers']);
        $this->assertContains('Content-Type: application/json', $request['headers']);
        $this->assertSame([
            'messages' => [
                [
                    'sender' => 'Appwrite',
                    'destinations' => [['to' => '+971501234567'], ['to' => '+96170123456']],
                    'content' => ['text' => 'Your code is 123456'],
                ],
            ],
            'options' => ['type' => 'transactional'],
        ], $request['body']);

        $this->assertSame(2, $response['deliveredTo']);
        $this->assertSame('+971501234567', $response['results'][0]['recipient']);
        $this->assertSame('success', $response['results'][0]['status']);
        $this->assertSame('+96170123456', $response['results'][1]['recipient']);
        $this->assertSame('success', $response['results'][1]['status']);
    }

    public function testMessageSenderIsUsedWhenNoneIsConfigured(): void
    {
        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8');

        $stub->send(new SMS(to: ['+971501234567'], content: 'Hello', from: 'Shop'));

        $this->assertSame('Shop', $stub->capturedRequests[0]['body']['messages'][0]['sender']);
    }

    public function testEndpointOverrideIsUsed(): void
    {
        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8', from: 'Appwrite', endpoint: 'http://127.0.0.1:8080/');

        $stub->send(new SMS(to: ['+971501234567'], content: 'Hello'));

        $this->assertSame('http://127.0.0.1:8080/v1/messages', $stub->capturedRequests[0]['url']);
    }

    public function testRejectedDestinationFailsOnlyThatRecipient(): void
    {
        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8', from: 'Appwrite');
        $stub->stubResponses[] = ['statusCode' => 202, 'response' => ['bulkId' => 'bulk-1', 'messages' => [
            ['messageId' => 'msg-1', 'to' => '971501234567', 'status' => ['groupId' => 1, 'groupName' => 'PENDING']],
            [
                'messageId' => 'msg-2',
                'to' => '123',
                'status' => ['groupId' => 5, 'groupName' => 'REJECTED', 'name' => 'REJECTED_DESTINATION'],
                'error' => ['code' => 'INVALID_DESTINATION', 'description' => 'The destination is not a valid phone number.', 'permanent' => true],
            ],
        ]]];

        $response = $stub->send(new SMS(to: ['+971501234567', '123'], content: 'Hello'));

        $this->assertSame(1, $response['deliveredTo']);
        $this->assertSame('success', $response['results'][0]['status']);
        $this->assertSame('failure', $response['results'][1]['status']);
        $this->assertSame('123', $response['results'][1]['recipient']);
        $this->assertSame('The destination is not a valid phone number.', $response['results'][1]['error']);
        $this->assertTrue($response['results'][1]['permanent']);
    }

    public function testRejectionWithoutErrorObjectUsesTheStatus(): void
    {
        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8', from: 'Appwrite');
        $stub->stubResponses[] = ['statusCode' => 202, 'response' => ['messages' => [
            ['to' => '971501239901', 'status' => ['groupName' => 'REJECTED', 'name' => 'REJECTED_ROUTE_NOT_AVAILABLE', 'description' => 'No route to this network.']],
        ]]];

        $response = $stub->send(new SMS(to: ['+971501239901'], content: 'Hello'));

        $this->assertSame(0, $response['deliveredTo']);
        $this->assertSame('No route to this network.', $response['results'][0]['error']);
        $this->assertFalse($response['results'][0]['permanent']);
    }

    public function testErrorEnvelopeIsSurfacedForEveryRecipient(): void
    {
        $stub = new WayvzStub('sk_live_revoked', from: 'Appwrite');
        $stub->stubResponses[] = ['statusCode' => 401, 'response' => ['error' => [
            'code' => 'UNAUTHORIZED',
            'message' => 'The API key is not valid.',
            'requestId' => 'req-1',
        ]]];

        $response = $stub->send(new SMS(to: ['+971501234567', '+96170123456'], content: 'Hello'));

        $this->assertSame(0, $response['deliveredTo']);
        foreach ($response['results'] as $result) {
            $this->assertSame('failure', $result['status']);
            $this->assertSame('UNAUTHORIZED The API key is not valid. (request req-1)', $result['error']);
            $this->assertSame(401, $result['code']);
        }
    }

    public function testErrorWithoutBodyReportsTheStatusCode(): void
    {
        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8', from: 'Appwrite');
        $stub->stubResponses[] = ['statusCode' => 502, 'response' => 'Bad Gateway'];

        $response = $stub->send(new SMS(to: ['+971501234567'], content: 'Hello'));

        $this->assertSame('failure', $response['results'][0]['status']);
        $this->assertSame('HTTP 502', $response['results'][0]['error']);
    }

    public function testTransportFailureIsReported(): void
    {
        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8', from: 'Appwrite');
        $stub->stubResponses[] = ['statusCode' => 0, 'response' => null, 'error' => 'Connection refused'];

        $response = $stub->send(new SMS(to: ['+971501234567'], content: 'Hello'));

        $this->assertSame('failure', $response['results'][0]['status']);
        $this->assertSame('Connection refused', $response['results'][0]['error']);
    }

    public function testMoreThanTheDestinationLimitIsRefused(): void
    {
        $this->expectException(\Exception::class);
        $this->expectExceptionMessage('WAYVZ can only send 1000 messages per request.');

        $stub = new WayvzStub('sk_test_Ab3xKq9mP2wR5tY8', from: 'Appwrite');
        $recipients = array_map(fn (int $i): string => \sprintf('+97150%07d', $i), range(0, 1000));

        $stub->send(new SMS(to: $recipients, content: 'Hello'));
    }
}

class WayvzStub extends Wayvz
{
    /**
     * @var array<array{url: string, method: string, headers: array<string>, body: mixed}>
     */
    public array $capturedRequests = [];

    /**
     * @var array<array{statusCode: int, response: array<string, mixed>|string|null, error?: string}>
     */
    public array $stubResponses = [];

    /**
     * @param  array<string>  $headers
     * @param  array<string, mixed>|null  $body
     * @return array{url: string, statusCode: int, response: array<string, mixed>|string|null, headers: array<string, string>, error: string, errorCode: int}
     */
    #[\Override]
    protected function request(
        string $method,
        string $url,
        array $headers = [],
        ?array $body = null,
        int $timeout = 30,
        int $connectTimeout = 10,
    ): array {
        $this->capturedRequests[] = [
            'method' => $method,
            'url' => $url,
            'headers' => $headers,
            'body' => $body,
        ];

        $stub = array_shift($this->stubResponses) ?? ['statusCode' => 202, 'response' => ['messages' => []]];

        return [
            'url' => $url,
            'statusCode' => $stub['statusCode'],
            'response' => $stub['response'],
            'headers' => [],
            'error' => $stub['error'] ?? '',
            'errorCode' => 0,
        ];
    }
}
