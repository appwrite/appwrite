<?php

declare(strict_types=1);

namespace Utopia\Cache\Codec;

use RuntimeException;
use Utopia\Cache\Codec;
use Utopia\Telemetry\Adapter as Telemetry;
use Utopia\Telemetry\Counter;

/**
 * Reads every encoding, writes one of them.
 *
 * A cache that switches codecs outright turns every stored entry into a miss
 * at once, and on a busy cache that is every request falling through to the
 * database together. Reading all of them lets the writer change while the
 * entries written before it are still served, and they age out on their own
 * TTL.
 *
 * Readers are picked from the leading bytes: igbinary's header, then
 * MessagePack's (`F5 'M'`), then JSON. A MessagePack entry read where
 * ext-msgpack is not loaded throws, which adapters treat as a miss. Rust's
 * `utopia_cache::Compat` reads the same way.
 */
final class Compat implements Codec
{
    /** igbinary's header: a NUL byte and the format version, currently 2. */
    private const string IGBINARY_MAGIC = "\x00\x00\x00\x02";

    /** MessagePack's marker, the first two bytes of its header. */
    private const string MESSAGEPACK_MARKER = "\xF5M";

    /**
     * Decodes by format, while the cache moves off igbinary. Temporary: it
     * goes with the igbinary reader, once no igbinary entry is read.
     */
    private static ?Counter $decodes = null;

    private readonly Json $json;
    private ?Igbinary $igbinary;
    private ?MessagePack $messagePack;

    public function __construct(private readonly Json|Igbinary|MessagePack $writer = new Json())
    {
        $this->json = $writer instanceof Json ? $writer : new Json();
        $this->igbinary = $writer instanceof Igbinary ? $writer : null;
        $this->messagePack = $writer instanceof MessagePack ? $writer : null;
    }

    /**
     * Count decodes by format (`cache.decode`, attribute `format`: igbinary,
     * msgpack, json or unsupported) on `$telemetry`, in every Compat of this
     * process. {@see \Utopia\Cache\Cache::setTelemetry()} calls it: codecs
     * sit behind pools that create their adapters lazily, out of reach of
     * per-instance wiring.
     */
    public static function observe(Telemetry $telemetry): void
    {
        self::$decodes = $telemetry->createCounter('cache.decode', '{decode}', 'Cache entries decoded, by format.');
    }

    public function encode(mixed $value): string
    {
        return $this->writer->encode($value);
    }

    public function decode(string $value): mixed
    {
        $format = self::formatOf($value);
        self::$decodes?->add(1, ['format' => $format]);

        return match ($format) {
            'igbinary' => ($this->igbinary ??= new Igbinary())->decode($value),
            'msgpack' => ($this->messagePack ??= new MessagePack())->decode($value),
            'json' => $this->json->decode($value),
            default => throw new RuntimeException('Value carries an unsupported igbinary format version.'),
        };
    }

    /**
     * The format the leading bytes name.
     *
     * The formats cannot be confused: an igbinary payload opens with a NUL,
     * which no JSON document may contain at all, let alone begin with, and a
     * MessagePack one with 0xF5, which is never valid UTF-8.
     */
    private static function formatOf(string $value): string
    {
        if (str_starts_with($value, self::IGBINARY_MAGIC)) {
            return 'igbinary';
        }
        if (str_starts_with($value, self::MESSAGEPACK_MARKER)) {
            return 'msgpack';
        }
        if ($value !== '' && $value[0] === "\x00") {
            return 'unsupported';
        }

        return 'json';
    }
}
