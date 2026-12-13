<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;
use Utopia\Cache\Codec\Compat;
use Utopia\Cache\Codec\Igbinary;
use Utopia\Cache\Codec\Json;
use Utopia\Cache\Codec\MessagePack;
use Utopia\Cache\Envelope;
use Utopia\Telemetry\Adapter\Test as TestTelemetry;
use Utopia\Telemetry\Counter;

/**
 * The entries Rust's `utopia_cache::MessagePack` is checked against
 * (crates/utopia/cache/tests/fixtures/msgpack/codec.json): each decodes to its
 * value, and each value encodes back to the same entry below the compression
 * threshold, and above it to one that decodes the same.
 */
final class MessagePackCodecTest extends TestCase
{
    private const string FIXTURE = __DIR__.'/../../../crates/utopia/cache/tests/fixtures/msgpack/codec.json';

    protected function setUp(): void
    {
        if (! \function_exists('msgpack_pack')) {
            $this->markTestSkipped('The msgpack extension is not loaded.');
        }
    }

    public function test_reads_and_writes_the_shared_entries(): void
    {
        if (! is_file(self::FIXTURE) || ! \function_exists('igbinary_unserialize')) {
            $this->markTestSkipped('The shared fixture needs the Appwrite repository and igbinary.');
        }
        $codec = new MessagePack();
        /** @var array{cases: list<array{name: string, igbinary: string, entry: string}>} $fixture */
        $fixture = json_decode((string) file_get_contents(self::FIXTURE), true, flags: JSON_THROW_ON_ERROR);
        $cases = $fixture['cases'];
        $compressed = 0;
        foreach ($cases as $case) {
            $value = igbinary_unserialize((string) hex2bin($case['igbinary']));
            $entry = (string) hex2bin($case['entry']);
            $this->assertSame(var_export($value, true), var_export($codec->decode($entry), true), $case['name']);
            $ours = $codec->encode($value);
            if (\ord($entry[3]) === 0) {
                $this->assertSame(bin2hex($entry), bin2hex($ours), $case['name']);
            } else {
                $compressed++;
                $this->assertSame(substr($entry, 0, 4), substr($ours, 0, 4), $case['name']);
                $this->assertSame(var_export($value, true), var_export($codec->decode($ours), true), $case['name']);
            }
        }
        $this->assertGreaterThan(0, $compressed);
    }

    public function test_keeps_objects_floats_and_binary(): void
    {
        $codec = new MessagePack();
        $value = ['prefs' => new stdClass(), 'theme' => (object) ['dark' => true], 'one' => 1.0, 'bytes' => "\xff\x00", 'list' => [], 'map' => [1 => 'a']];
        $this->assertSame(var_export($value, true), var_export($codec->decode($codec->encode($value)), true));
        $this->assertNull($codec->decode($codec->encode(null)));
        $this->assertFalse($codec->decode($codec->encode(false)));
    }

    public function test_compresses_from_the_threshold(): void
    {
        $codec = new MessagePack();
        // str16: three bytes of header, so 1020 bytes pack to 1023 and 1021 to 1024.
        $this->assertSame("\x00", $codec->encode(str_repeat('a', 1020))[3]);
        $this->assertSame("\x01", $codec->encode(str_repeat('a', 1021))[3]);
        $this->assertSame(str_repeat('a', 1021), $codec->decode($codec->encode(str_repeat('a', 1021))));
    }

    public function test_refuses_to_write_what_it_would_not_read(): void
    {
        $codec = new MessagePack();
        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('payload limit');
        // A 64 MiB string and its packed copy: more than a default memory_limit.
        $limit = ini_get('memory_limit');
        ini_set('memory_limit', '512M');
        try {
            // Packs to MAX_INFLATED plus its str32 header: past what a reader inflates.
            $codec->encode(str_repeat('a', MessagePack::MAX_INFLATED));
        } finally {
            ini_set('memory_limit', $limit);
        }
    }

    public function test_carries_the_envelope(): void
    {
        $envelope = new Envelope(new MessagePack());
        $stored = $envelope->encode('hello', 1700000000);
        $this->assertStringStartsWith(MessagePack::MARKER, $stored);
        $this->assertSame('hello', $envelope->decode($stored, 60, 1700000059));
        $this->assertFalse($envelope->decode($stored, 60, 1700000060));
    }

    public function test_refuses_what_it_did_not_write(): void
    {
        $codec = new MessagePack();
        $foreign = [
            'json' => new Json()->encode('hello'),
            'version 2' => "\xF5M\x02\x00\xa5hello",
            'unknown flag' => "\xF5M\x01\x02\xa5hello",
            'flagged deflated, but not' => "\xF5M\x01\x01\xa5hello",
            'truncated' => "\xF5M\x01\x00\x92\x01",
            'header only' => "\xF5M\x01\x00",
            'trailing bytes' => "\xF5M\x01\x00\xa5hellojunk",
            'empty' => '',
        ];
        if (\function_exists('igbinary_serialize')) {
            $foreign['igbinary'] = new Igbinary()->encode('hello');
        }
        foreach ($foreign as $why => $bytes) {
            try {
                $codec->decode($bytes);
                $this->fail("decoded $why");
            } catch (RuntimeException) {
                $this->addToAssertionCount(1);
            }
        }
    }

    /**
     * Leading bytes → the format Compat reads them as and what it reads. Rust's
     * `compat_reads_every_format_and_writes_its_writer_s`
     * (crates/utopia/cache/tests/msgpack.rs) asserts the same table.
     *
     * @return list<array{string, string, ?int}>
     */
    private static function compatTable(): array
    {
        return [
            ['000000020601', 'igbinary', 1],
            ['f54d010001', 'msgpack', 1],
            ['31', 'json', 1],
            ['000000010601', 'unsupported', null],
            ['f54e0100', 'json', null],
            ['', 'json', null],
        ];
    }

    public function test_compat_reads_by_leading_bytes(): void
    {
        if (! \function_exists('igbinary_serialize')) {
            $this->markTestSkipped('Compat reads igbinary with ext-igbinary.');
        }
        foreach ([new Compat(), new Compat(new Igbinary()), new Compat(new MessagePack())] as $compat) {
            foreach (self::compatTable() as [$hex, $format, $value]) {
                try {
                    $this->assertSame($value, $compat->decode((string) hex2bin($hex)), "$hex ($format)");
                } catch (\Throwable) {
                    // Adapters read any decode failure as a miss (Envelope::decode()).
                    $this->assertNull($value, "$hex ($format) must read");
                }
            }
        }
    }

    public function test_compat_reads_the_shared_entries_and_writes_its_writers_bytes(): void
    {
        if (! is_file(self::FIXTURE) || ! \function_exists('igbinary_unserialize')) {
            $this->markTestSkipped('The shared fixture needs the Appwrite repository and igbinary.');
        }
        /** @var array{cases: list<array{name: string, igbinary: string, entry: string}>} $fixture */
        $fixture = json_decode((string) file_get_contents(self::FIXTURE), true, flags: JSON_THROW_ON_ERROR);
        foreach ($fixture['cases'] as $case) {
            $value = igbinary_unserialize((string) hex2bin($case['igbinary']));
            foreach ([new Compat(), new Compat(new Igbinary())] as $compat) {
                $this->assertSame(var_export($value, true), var_export($compat->decode((string) hex2bin($case['entry'])), true), $case['name']);
            }
            $this->assertSame(new Igbinary()->encode($value), new Compat(new Igbinary())->encode($value), $case['name']);
        }
    }

    public function test_compat_counts_decodes_by_format(): void
    {
        $telemetry = new class () extends TestTelemetry {
            /** @var list<string> */
            public array $formats = [];

            public function createCounter(string $name, ?string $unit = null, ?string $description = null, array $advisory = []): Counter
            {
                return new class (function (string $format): void {
                    $this->formats[] = $format;
                }) extends Counter {
                    /** @param \Closure(string): void $record */
                    public function __construct(private readonly \Closure $record)
                    {
                    }

                    public function add(float|int $amount, iterable $attributes = []): void
                    {
                        foreach ($attributes as $key => $attribute) {
                            if ($key === 'format' && \is_string($attribute)) {
                                ($this->record)($attribute);
                            }
                        }
                    }
                };
            }
        };
        Compat::observe($telemetry);
        try {
            $compat = new Compat(new MessagePack());
            foreach (self::compatTable() as [$hex]) {
                try {
                    $compat->decode((string) hex2bin($hex));
                } catch (\Throwable) {
                }
            }
            $this->assertSame(array_column(self::compatTable(), 1), $telemetry->formats);
        } finally {
            Compat::observe(new TestTelemetry());
        }
    }
}
