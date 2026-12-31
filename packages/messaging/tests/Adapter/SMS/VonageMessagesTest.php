<?php

declare(strict_types=1);

namespace Utopia\Messaging\Tests\Adapter\SMS;

use PHPUnit\Framework\TestCase;
use Utopia\Messaging\Adapter\SMS\VonageMessages;
use Utopia\Messaging\Messages\SMS;

final class VonageMessagesTest extends TestCase
{
    public function testPostsJsonWithBasicAuthToStrippedNumbers(): void
    {
        $adapter = $this->getMockBuilder(VonageMessages::class)
            ->setConstructorArgs(['key', 'secret', '+16175551212'])
            ->onlyMethods(['request'])
            ->getMock();
        $adapter->expects($this->once())
            ->method('request')
            ->with(
                'POST',
                'https://api.nexmo.com/v1/messages',
                $this->callback(fn (array $headers): bool => \in_array(
                    'Authorization: Basic ' . \base64_encode('key:secret'),
                    $headers,
                    true,
                )),
                $this->callback(fn (array $body): bool => $body === [
                    'message_type' => 'text',
                    'channel' => 'sms',
                    'to' => '447700900000',
                    'text' => 'Hi',
                    'from' => '16175551212',
                ]),
            )
            ->willReturn(['statusCode' => 200, 'response' => ['message' => [['status' => 'sent']]]]);

        $response = $adapter->send(new SMS(to: ['+447700900000'], content: 'Hi', from: 'Test'));

        $this->assertSame(1, $response['deliveredTo']);
        $this->assertSame('success', $response['results'][0]['status']);
    }

    public function testFallsBackToTheMessageSenderAndReportsErrorDetail(): void
    {
        $adapter = $this->getMockBuilder(VonageMessages::class)
            ->setConstructorArgs(['key', 'secret'])
            ->onlyMethods(['request'])
            ->getMock();
        $adapter->expects($this->once())
            ->method('request')
            ->with(
                'POST',
                'https://api.nexmo.com/v1/messages',
                $this->anything(),
                $this->callback(fn (array $body): bool => ($body['from'] ?? null) === '447700900001'),
            )
            ->willReturn([
                'statusCode' => 400,
                'response' => ['title' => 'Bad Request', 'detail' => 'invalid to'],
            ]);

        $response = $adapter->send(new SMS(to: ['+447700900000'], content: 'Hi', from: '+447700900001'));

        $this->assertSame(0, $response['deliveredTo']);
        $this->assertSame('failure', $response['results'][0]['status']);
        $this->assertSame('invalid to', $response['results'][0]['error']);
    }
}
