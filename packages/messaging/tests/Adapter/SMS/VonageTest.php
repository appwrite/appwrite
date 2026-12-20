<?php

declare(strict_types=1);

namespace Utopia\Messaging\Tests\Adapter\SMS;

use PHPUnit\Framework\TestCase;
use Utopia\Messaging\Adapter\SMS\Vonage;
use Utopia\Messaging\Messages\SMS;

final class VonageTest extends TestCase
{
    public function testAcceptsOnlyTextAndIntegerZeroAsSuccess(): void
    {
        // Vonage's PHP SDK returns a string in test/SMS/responses/send-success.json.
        foreach ([['0', 1], [0, 1], ['1', 0], [null, 0], [false, 0], ['', 0]] as [$status, $delivered]) {
            $adapter = $this->getMockBuilder(Vonage::class)
                ->setConstructorArgs(['test', 'test'])
                ->onlyMethods(['request'])
                ->getMock();
            $adapter->expects($this->once())->method('request')->willReturn([
                'statusCode' => 200,
                'response' => ['messages' => [['to' => '447700900000', 'status' => $status]]],
            ]);

            $response = $adapter->send(new SMS(to: ['+447700900000'], content: 'Hi', from: 'Test'));

            $this->assertSame($delivered, $response['deliveredTo']);
            $this->assertSame($delivered === 1 ? 'success' : 'failure', $response['results'][0]['status']);
        }
    }
}
