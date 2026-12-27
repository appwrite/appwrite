<?php

declare(strict_types=1);

namespace Tests\Unit\PubSub;

use Appwrite\PubSub\Adapter\Redis;
use PHPUnit\Framework\TestCase;

final class RedisTest extends TestCase
{
    public function testPingRequiresAnExactEcho(): void
    {
        $client = new class () extends \Redis {
            public \Redis|string|bool $reply = 'PONG';

            public function ping(?string $message = null): \Redis|string|bool
            {
                return $this->reply;
            }
        };
        $adapter = new Redis($client);

        $this->assertTrue($adapter->ping());

        // PhpRedis returns true for any simple status reply, whatever its text.
        foreach ([true, 'UNEXPECTED', false] as $reply) {
            $client->reply = $reply;
            $this->assertFalse($adapter->ping(), 'Accepted ' . \var_export($reply, true) . ' as a healthy reply');
        }
    }
}
