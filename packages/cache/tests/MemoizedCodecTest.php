<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Codec;
use Utopia\Cache\Codec\Compat;
use Utopia\Cache\Codec\Igbinary;
use Utopia\Cache\Codec\Json;
use Utopia\Cache\Codec\Memoized;

final class MemoizedCodecTest extends TestCase
{
    /**
     * @var list<mixed> Values read through decodes(), held so that freeing one never offsets a measurement
     */
    private array $held = [];

    /**
     * @return iterable<string, array{Codec}>
     */
    public static function codecs(): iterable
    {
        yield 'json' => [new Json()];
        yield 'igbinary' => [new Igbinary()];
    }

    /**
     * An envelope-shaped value large enough to be kept.
     *
     * @return array<string, mixed>
     */
    private static function value(string $tag = 'a'): array
    {
        return [
            'time' => 1796000000,
            'data' => [
                'tag' => $tag,
                'attributes' => \array_map(static fn (int $i): array => ['key' => 'attr_'.$i, 'size' => 256, 'filters' => []], \range(1, 20)),
            ],
        ];
    }

    /**
     * The value at a path through nested arrays.
     */
    private function at(mixed $value, string ...$path): mixed
    {
        foreach ($path as $key) {
            $this->assertIsArray($value);
            $this->assertArrayHasKey($key, $value);
            $value = $value[$key];
        }

        return $value;
    }

    /**
     * Whether reading the payload decoded it, rather than returning a kept value: a decode allocates the value it
     * returns, a kept value is returned without allocating.
     */
    private function decodes(Memoized $memoized, string $payload): bool
    {
        $this->held[] = null;
        $slot = \array_key_last($this->held);
        $before = \memory_get_usage();
        $this->held[$slot] = $memoized->decode($payload);

        return \memory_get_usage() - $before > \strlen($payload) / 2;
    }

    private function emptyObjectAt(mixed $value, string ...$path): \stdClass
    {
        $object = $this->at($value, ...$path);
        $this->assertInstanceOf(\stdClass::class, $object);

        return $object;
    }

    #[DataProvider('codecs')]
    public function testDecodesLikeTheCodecItWraps(Codec $codec): void
    {
        $memoized = new Memoized($codec, minimumBytes: 512, keepAfter: 2);
        $payload = $codec->encode(self::value());

        for ($i = 0; $i < 4; $i++) {
            $this->assertSame($codec->decode($payload), $memoized->decode($payload));
        }
        $this->assertSame($codec->encode(self::value()), $memoized->encode(self::value()));
    }

    #[DataProvider('codecs')]
    public function testKeepsAPayloadOnceReadAsOftenAsAsked(Codec $codec): void
    {
        foreach ([1, 2, 3] as $keepAfter) {
            $inner = new CountingCodec($codec);
            $memoized = new Memoized($inner, minimumBytes: 512, keepAfter: $keepAfter);
            $payload = $codec->encode(self::value());

            for ($i = 0; $i < 6; $i++) {
                $memoized->decode($payload);
            }

            $this->assertSame($keepAfter, $inner->decodes);
        }
    }

    /**
     * @return iterable<string, array{Codec, int}>
     */
    public static function defaultKeepAfter(): iterable
    {
        yield 'json' => [new Json(), 2];
        yield 'igbinary' => [new Igbinary(), 4];
    }

    #[DataProvider('defaultKeepAfter')]
    public function testKeepsJsonPayloadsSoonerThanOthersByDefault(Codec $codec, int $reads): void
    {
        $memoized = new Memoized($codec, minimumBytes: 512);
        $payload = $codec->encode(self::value());

        for ($i = 1; $i <= $reads; $i++) {
            $this->assertTrue($this->decodes($memoized, $payload), "read {$i} decodes");
        }
        $this->assertFalse($this->decodes($memoized, $payload), 'the read after the payload was kept decodes');
    }

    #[DataProvider('codecs')]
    public function testNewBytesDecodeAfresh(Codec $codec): void
    {
        $memoized = new Memoized($codec, minimumBytes: 512, keepAfter: 2);
        $first = $codec->encode(self::value('first'));
        $second = $codec->encode(self::value('second'));

        $memoized->decode($first);
        $memoized->decode($first);

        $this->assertSame('second', $this->at($memoized->decode($second), 'data', 'tag'));
        $this->assertSame('first', $this->at($memoized->decode($first), 'data', 'tag'));
    }

    #[DataProvider('codecs')]
    public function testChangingADecodedValueLeavesLaterReadsAlone(Codec $codec): void
    {
        $memoized = new Memoized($codec, minimumBytes: 512, keepAfter: 2);
        $payload = $codec->encode(self::value());

        $memoized->decode($payload);
        $kept = $memoized->decode($payload);
        $this->assertIsArray($kept);
        $data = $kept['data'];
        $this->assertIsArray($data);
        $data['tag'] = 'changed';
        $attributes = $data['attributes'];
        $this->assertIsArray($attributes);
        foreach ($attributes as &$attribute) {
            $this->assertIsArray($attribute);
            $attribute['size'] = 0;
        }
        unset($attribute);
        $data['attributes'] = $attributes;
        $kept['data'] = $data;

        $this->assertSame($codec->decode($payload), $memoized->decode($payload));
        $this->assertNotSame($kept, $memoized->decode($payload));
    }

    #[DataProvider('codecs')]
    public function testNeverKeepsValuesHoldingObjects(Codec $codec): void
    {
        $inner = new CountingCodec($codec);
        $memoized = new Memoized($inner, minimumBytes: 512, keepAfter: 2);
        $value = self::value();
        $value['empty'] = new \stdClass();
        $payload = $codec->encode($value);

        $memoized->decode($payload);
        $changed = $this->emptyObjectAt($memoized->decode($payload), 'empty');
        $changed->changed = true;
        $third = $this->emptyObjectAt($memoized->decode($payload), 'empty');

        $this->assertSame(3, $inner->decodes);
        $this->assertNotSame($changed, $third);
        $this->assertSame([], \get_object_vars($third));
    }

    public function testNeverSharesTheEmptyObjectsOfJsonPayloads(): void
    {
        $memoized = new Memoized(new Json(), minimumBytes: 512, keepAfter: 2);
        $value = self::value();
        $value['nested'] = ['empty' => new \stdClass()];
        $payload = new Json()->encode($value);

        $memoized->decode($payload);
        $changed = $this->emptyObjectAt($memoized->decode($payload), 'nested', 'empty');
        $changed->changed = true;
        $third = $this->emptyObjectAt($memoized->decode($payload), 'nested', 'empty');

        $this->assertNotSame($changed, $third);
        $this->assertSame([], \get_object_vars($third));
    }

    public function testNeverKeepsValuesHoldingReferences(): void
    {
        $codec = new Igbinary();
        $inner = new CountingCodec($codec);
        $memoized = new Memoized($inner, minimumBytes: 512, keepAfter: 2);
        $value = self::value();
        $shared = 'shared';
        $value['left'] = &$shared;
        $value['right'] = &$shared;
        $payload = $codec->encode($value);

        $memoized->decode($payload);
        $second = $memoized->decode($payload);
        $this->assertIsArray($second);
        $second['left'] = 'changed';
        $third = $memoized->decode($payload);

        $this->assertSame(3, $inner->decodes);
        $this->assertSame('shared', $this->at($third, 'right'));
    }

    /**
     * @return iterable<string, array{Codec, int}>
     */
    public static function defaultMinimumBytes(): iterable
    {
        yield 'json' => [new Json(), 512];
        yield 'igbinary' => [new Igbinary(), 1536];
    }

    #[DataProvider('defaultMinimumBytes')]
    public function testKeepsOnlyPayloadsOfTheDefaultMinimumSize(Codec $codec, int $minimumBytes): void
    {
        $overhead = \strlen($codec->encode(['time' => 1, 'data' => \str_repeat('x', 1000)])) - 1000;
        foreach ([$minimumBytes - 1 => true, $minimumBytes => false] as $length => $decodesAgain) {
            $memoized = new Memoized($codec, keepAfter: 1);
            $payload = $codec->encode(['time' => 1, 'data' => \str_repeat('x', $length - $overhead)]);
            $this->assertSame($length, \strlen($payload));

            $this->assertTrue($this->decodes($memoized, $payload));
            $this->assertSame($decodesAgain, $this->decodes($memoized, $payload), "{$length} bytes");
        }
    }

    /**
     * @return iterable<string, array{Codec, int}>
     */
    public static function formats(): iterable
    {
        yield 'json' => [new Json(), 2];
        yield 'igbinary' => [new Igbinary(), 4];
    }

    #[DataProvider('formats')]
    public function testTellsTheFormatFromThePayloadNotTheCodec(Codec $codec, int $reads): void
    {
        // A wrapper hides which codec it wraps, as Compat does; the defaults follow the payload.
        $inner = new CountingCodec($codec);
        $memoized = new Memoized($inner);
        $value = self::value();
        $value['padding'] = \str_repeat('x', 2048);
        $payload = $codec->encode($value);

        for ($i = 0; $i < 6; $i++) {
            $memoized->decode($payload);
        }

        $this->assertSame($reads, $inner->decodes);
    }

    public function testKeepsEachFormatOfACodecReadingSeveralByItsOwnDefaults(): void
    {
        $json = new Json();
        $igbinary = new Igbinary();
        $inner = new CountingCodec(new readonly class ($json, $igbinary) implements Codec {
            public function __construct(private Json $json, private Igbinary $igbinary)
            {
            }

            public function encode(mixed $value): string
            {
                return $this->json->encode($value);
            }

            public function decode(string $value): mixed
            {
                return \str_starts_with($value, "\x00") ? $this->igbinary->decode($value) : $this->json->decode($value);
            }
        });
        $memoized = new Memoized($inner);
        $value = self::value();
        $value['padding'] = \str_repeat('x', 2048);

        for ($i = 0; $i < 6; $i++) {
            $memoized->decode($json->encode($value));
            $memoized->decode($igbinary->encode($value));
        }

        $this->assertSame(2 + 4, $inner->decodes);
    }

    public function testChecksTextPayloadsThatAreNotJsonForReferences(): void
    {
        $codec = new SerializeCodec();
        $inner = new CountingCodec($codec);
        $memoized = new Memoized($inner, minimumBytes: 512, keepAfter: 2);
        $value = self::value();
        $shared = 'shared';
        $value['left'] = &$shared;
        $value['right'] = &$shared;
        $payload = $codec->encode($value);

        $memoized->decode($payload);
        $second = $memoized->decode($payload);
        $this->assertIsArray($second);
        $second['left'] = 'changed';
        $third = $memoized->decode($payload);

        $this->assertSame(3, $inner->decodes);
        $this->assertSame('shared', $this->at($third, 'right'));
    }

    public function testKeepsEachFormatReadThroughCompatByItsOwnDefaults(): void
    {
        $memoized = new Memoized(new Compat());
        $value = self::value();
        $value['padding'] = \str_repeat('x', 2048);
        $json = new Json()->encode($value);
        $igbinary = new Igbinary()->encode($value);

        foreach ([[$json, 2], [$igbinary, 4]] as [$payload, $reads]) {
            for ($i = 1; $i <= $reads; $i++) {
                $this->assertTrue($this->decodes($memoized, $payload), "read {$i} decodes");
            }
            $this->assertFalse($this->decodes($memoized, $payload), 'the read after the payload was kept decodes');
        }
    }

    public function testChecksIgbinaryPayloadsReadThroughCompatForReferences(): void
    {
        $memoized = new Memoized(new Compat(), minimumBytes: 512, keepAfter: 2);
        $value = self::value();
        $shared = 'shared';
        $value['left'] = &$shared;
        $value['right'] = &$shared;
        $payload = new Igbinary()->encode($value);

        $memoized->decode($payload);
        $second = $memoized->decode($payload);
        $this->assertIsArray($second);
        $second['left'] = 'changed';

        $this->assertSame('shared', $this->at($memoized->decode($payload), 'right'));
    }

    public function testNeverKeepsValuesHoldingResources(): void
    {
        $codec = new StreamCodec();
        $inner = new CountingCodec($codec);
        $memoized = new Memoized($inner, minimumBytes: 512, keepAfter: 2);
        $payload = $codec->encode(self::value());

        $streams = [];
        for ($i = 0; $i < 3; $i++) {
            $streams[] = $this->at($memoized->decode($payload), 'stream');
        }

        $this->assertSame(3, $inner->decodes);
        $this->assertNotSame($streams[1], $streams[2]);
    }

    public function testChecksJsonPayloadsOfOtherCodecsForReferences(): void
    {
        $codec = new ReferencingJsonCodec();
        $inner = new CountingCodec($codec);
        $memoized = new Memoized($inner, minimumBytes: 512, keepAfter: 2);
        $value = self::value();
        $value['left'] = 'shared';
        $payload = $codec->encode($value);
        $this->assertStringStartsWith('{', $payload);

        $memoized->decode($payload);
        $second = $memoized->decode($payload);
        $this->assertIsArray($second);
        $second['left'] = 'changed';
        $third = $memoized->decode($payload);

        $this->assertSame(3, $inner->decodes);
        $this->assertSame('shared', $this->at($third, 'right'));
    }

    #[DataProvider('codecs')]
    public function testDoesNotKeepPayloadsBelowTheMinimumSize(Codec $codec): void
    {
        $inner = new CountingCodec($codec);
        $memoized = new Memoized($inner, minimumBytes: 512, keepAfter: 2);
        $payload = $codec->encode(['time' => 1, 'data' => 'small']);

        for ($i = 0; $i < 3; $i++) {
            $this->assertSame(['time' => 1, 'data' => 'small'], $memoized->decode($payload));
        }
        $this->assertSame(3, $inner->decodes);
    }

    #[DataProvider('codecs')]
    public function testDropsTheOldestPayloadsPastTheBound(Codec $codec): void
    {
        $inner = new CountingCodec($codec);
        $payloads = \array_map(static fn (string $tag): string => $codec->encode(self::value($tag)), ['a', 'b', 'c']);
        $before = \memory_get_usage();
        $decoded = $codec->decode($payloads[0]);
        $size = \strlen($payloads[0]) + \memory_get_usage() - $before;
        unset($decoded);
        // Room for two payloads with their decoded values, not three.
        $memoized = new Memoized($inner, minimumBytes: 512, maximumBytes: (int) ($size * 2.5), keepAfter: 2);

        foreach ($payloads as $payload) {
            $memoized->decode($payload);
            $memoized->decode($payload);
        }
        $inner->decodes = 0;

        $this->assertSame('b', $this->at($memoized->decode($payloads[1]), 'data', 'tag'));
        $this->assertSame('c', $this->at($memoized->decode($payloads[2]), 'data', 'tag'));
        $this->assertSame(0, $inner->decodes);

        $this->assertSame('a', $this->at($memoized->decode($payloads[0]), 'data', 'tag'));
        $this->assertSame(1, $inner->decodes);
    }

    #[DataProvider('codecs')]
    public function testDoesNotKeepAValueLargerThanTheBound(Codec $codec): void
    {
        $inner = new CountingCodec($codec);
        $payload = $codec->encode(self::value());
        // Room for the payload, not for what it decodes to.
        $memoized = new Memoized($inner, minimumBytes: 512, maximumBytes: \strlen($payload) + 1, keepAfter: 2);

        for ($i = 0; $i < 3; $i++) {
            $memoized->decode($payload);
        }

        $this->assertSame(3, $inner->decodes);
    }

    #[DataProvider('codecs')]
    public function testDecodeFailuresStillThrow(Codec $codec): void
    {
        $memoized = new Memoized($codec, minimumBytes: 512, keepAfter: 2);
        $garbage = "\x00\x01".\str_repeat('not a payload ', 100);

        $failures = 0;
        for ($i = 0; $i < 3; $i++) {
            try {
                $memoized->decode($garbage);
            } catch (\Throwable) {
                $failures++;
            }
        }

        $this->assertSame(3, $failures);
    }
}
