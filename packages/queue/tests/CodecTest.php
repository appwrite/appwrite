<?php

declare(strict_types=1);

namespace Utopia\Queue\Tests;

use PHPUnit\Framework\TestCase;
use Utopia\Queue\Codec\Json;

final class CodecTest extends TestCase
{
    /**
     * The envelope shapes both brokers build, plus the payload matrix the E2E
     * suite publishes: whatever a codec writes must come back identical.
     *
     */
    public function testRoundTripsAnEnvelope(): void
    {
        $envelope = [
            'pid' => '65e2a1b8c9d0e1.23456789',
            'queue' => 'v1-stats-usage',
            'timestamp' => 1758067200,
            'attempts' => 2,
            'payload' => [
                'string' => 'utopia',
                'int' => 42,
                'float' => 1.5,
                'true' => true,
                'false' => false,
                'null' => null,
                'list' => [1, 2, 3],
                'assoc' => ['nested' => ['deep' => 'value']],
                'empty' => [],
            ],
        ];

        $codec = new Json();
        $this->assertSame($envelope, $codec->decode($codec->encode($envelope)));
    }

    public function testDecodeThrowsOnForeignBytes(): void
    {
        $this->expectException(\Throwable::class);

        new Json()->decode("\x1f\x8b not a payload this codec wrote");
    }

    public function testJsonWritesTheHistoricalWireFormat(): void
    {
        $this->assertSame(
            '{"pid":"a","queue":"mail","timestamp":1,"payload":[]}',
            new Json()->encode(['pid' => 'a', 'queue' => 'mail', 'timestamp' => 1, 'payload' => []]),
        );
    }

    public function testContentTypeNamesTheWireFormat(): void
    {
        $this->assertSame('application/json', new Json()->contentType());
    }
}
