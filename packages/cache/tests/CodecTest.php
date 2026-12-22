<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Codec;
use Utopia\Cache\Codec\Compat;
use Utopia\Cache\Codec\Igbinary;
use Utopia\Cache\Codec\Json;

final class CodecTest extends TestCase
{
    /**
     * @return iterable<string, array{Codec}>
     */
    public static function codecs(): iterable
    {
        yield 'json' => [new Json()];
        yield 'igbinary' => [new Igbinary()];
        yield 'compat writing json' => [new Compat()];
        yield 'compat writing igbinary' => [new Compat(new Igbinary())];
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

    public function testJsonDecodesObjectsToArrays(): void
    {
        $this->assertSame(['a' => ['b' => 1]], new Json()->decode('{"a":{"b":1}}'));
    }

    public function testJsonWritesTheHistoricalWireFormat(): void
    {
        $this->assertSame('{"time":1,"data":"x"}', new Json()->encode(['time' => 1, 'data' => 'x']));
    }

    public function testIgbinaryDecodesItsOwnNull(): void
    {
        $codec = new Igbinary();
        $this->assertNull($codec->decode($codec->encode(null)));
    }

    public function testIgbinaryRejectsEmptyInput(): void
    {
        $this->expectException(\RuntimeException::class);
        new Igbinary()->decode('');
    }

    public function testCompatReadsEitherEncoding(): void
    {
        $value = ['time' => 1, 'data' => ['a' => 1, 'empty' => new \stdClass()]];

        foreach ([new Compat(), new Compat(new Igbinary())] as $compat) {
            $this->assertSame(json_encode($value), json_encode($compat->decode(new Json()->encode($value))));
            $this->assertSame(json_encode($value), json_encode($compat->decode(new Igbinary()->encode($value))));
        }
    }

    /**
     * Step one of the cutover: read both, write what yesterday's release wrote.
     */
    public function testCompatWritesItsWritersFormat(): void
    {
        $value = ['time' => 1, 'data' => 'x'];

        $this->assertSame(new Json()->encode($value), new Compat()->encode($value));

        $written = new Compat(new Igbinary())->encode($value);
        $this->assertSame(new Igbinary()->encode($value), $written);
        $this->assertSame($value, new Compat()->decode($written), 'a JSON writer must still read what igbinary wrote');
    }

    public function testCompatRefusesAnUnknownBinaryFormat(): void
    {
        $this->expectException(\Throwable::class);

        new Compat()->decode("\x00\x00\x00\x09anything");
    }

    public function testCompatRefusesGarbage(): void
    {
        $this->expectException(\Throwable::class);

        new Compat(new Igbinary())->decode('not a payload');
    }

    public function testCompatRefusesATruncatedIgbinaryPayload(): void
    {
        $this->expectException(\Throwable::class);

        new Compat()->decode(substr(new Igbinary()->encode(['time' => 1, 'data' => 'x']), 0, 8));
    }

    public function testCompatRefusesEmptyInput(): void
    {
        $this->expectException(\Throwable::class);

        new Compat()->decode('');
    }
}
