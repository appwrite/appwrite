<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Codec;
use Utopia\Cache\Codec\MessagePack;

final class CodecTest extends TestCase
{
    /**
     * @return iterable<string, array{Codec}>
     */
    public static function codecs(): iterable
    {
        yield 'msgpack' => [new MessagePack()];
    }

    #[DataProvider('codecs')]
    public function testRoundTripsScalarsAndArrays(Codec $codec): void
    {
        foreach (['text', 42, 1.5, true, null, [], ['a' => 1, 'b' => [2, 3]], [1, 2, 3]] as $value) {
            $this->assertSame($value, $codec->decode($codec->encode($value)));
        }
    }

    #[DataProvider('codecs')]
    public function testPreservesEmptyObjects(Codec $codec): void
    {
        $value = [
            'empty' => new \stdClass(),
            'nested' => ['empty' => new \stdClass()],
            'list' => [new \stdClass(), ['x' => 1]],
            'emptyArray' => [],
        ];

        $this->assertSame(
            '{"empty":{},"nested":{"empty":{}},"list":[{},{"x":1}],"emptyArray":[]}',
            json_encode($codec->decode($codec->encode($value))),
        );
    }

    #[DataProvider('codecs')]
    public function testDecodeThrowsOnForeignBytes(Codec $codec): void
    {
        $this->expectException(\Throwable::class);
        $codec->decode("\x00\x01not a payload");
    }
}
