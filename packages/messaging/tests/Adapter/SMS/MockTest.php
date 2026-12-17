<?php

declare(strict_types=1);

namespace Utopia\Messaging\Tests\Adapter\SMS;

use PHPUnit\Framework\TestCase;
use Utopia\Messaging\Adapter\SMS\Mock;
use Utopia\Messaging\Messages\SMS;

final class MockTest extends TestCase
{
    public function testDeliveredCountMatchesRecipientResults(): void
    {
        foreach ([200, 202, 400] as $code) {
            $adapter = $this->getMockBuilder(Mock::class)
                ->setConstructorArgs(['fake', 'test'])
                ->onlyMethods(['request'])
                ->getMock();
            $adapter->expects($this->once())->method('request')->willReturn([
                'statusCode' => $code,
                'response' => [],
            ]);

            $response = $adapter->send(new SMS(to: ['+91000', '+91001'], content: 'Hi', from: 'Test'));

            $status = $code === 200 ? 'success' : 'failure';
            $this->assertSame([$status, $status], array_column($response['results'], 'status'));
            $this->assertSame($code === 200 ? 2 : 0, $response['deliveredTo'], "HTTP {$code}");
        }
    }
}
