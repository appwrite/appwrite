<?php

declare(strict_types=1);

namespace Utopia\Cache\Codec;

use RuntimeException;
use Utopia\Cache\Codec;

/**
 * MessagePack payloads behind a 4-byte header, for a cache PHP and Rust share:
 * the format both runtimes read natively (the `msgpack` extension here,
 * `utopia_cache::MessagePack` in Rust), laid out as the extension lays out
 * PHP values, so `{}` stays an object and `1.0` a float.
 *
 * An entry is `"\xF5M"` (a marker no other codec starts with: `\xF5` is never
 * valid UTF-8, so never JSON, and igbinary starts with a NUL), the format
 * version (1), a flags byte and the payload. A payload of {@see self::COMPRESS_FROM}
 * bytes or more is compressed with `gzcompress($payload, 1)` and flagged
 * {@see self::DEFLATED}: MessagePack repeats every key, which igbinary does not,
 * so documents are 2.5 to 5 times larger uncompressed and a third to a sixth
 * of igbinary's size compressed.
 *
 * Bytes without the header, of another version, with unknown flags, that
 * inflate past {@see self::MAX_INFLATED} or that are not exactly one
 * MessagePack value (the extension warns on extra bytes, and its warnings are
 * thrown) throw, which adapters treat as a miss. A value that packs past
 * {@see self::MAX_INFLATED} is not encoded.
 *
 * The extension must keep `msgpack.php_only` on (its default): without it an
 * object's properties come back as a list, and `{}` as `[]`.
 */
final class MessagePack implements Codec
{
    public const string MARKER = "\xF5M";

    public const int VERSION = 1;

    public const int DEFLATED = 0x01;

    public const int COMPRESS_FROM = 1024;

    public const int MAX_INFLATED = 64 << 20;

    public function __construct()
    {
        if (! \function_exists('msgpack_pack')) {
            throw new RuntimeException('The msgpack extension is required for the MessagePack codec.');
        }
        if (! filter_var(\ini_get('msgpack.php_only'), FILTER_VALIDATE_BOOLEAN)) {
            throw new RuntimeException('The MessagePack codec needs msgpack.php_only on, so objects survive.');
        }
    }

    public function encode(mixed $value): string
    {
        $payload = self::guarded(static fn (): string => msgpack_pack($value));
        if (\strlen($payload) > self::MAX_INFLATED) {
            // Readers refuse to inflate past the limit: never store what they cannot read.
            throw new RuntimeException('Value packs past the MessagePack payload limit.');
        }
        if (\strlen($payload) < self::COMPRESS_FROM) {
            return self::MARKER.\chr(self::VERSION)."\x00".$payload;
        }

        $compressed = gzcompress($payload, 1);
        if ($compressed === false) {
            throw new RuntimeException('Could not compress the MessagePack payload.');
        }

        return self::MARKER.\chr(self::VERSION).\chr(self::DEFLATED).$compressed;
    }

    public function decode(string $value): mixed
    {
        if (\strlen($value) < 5 || ! str_starts_with($value, self::MARKER) || \ord($value[2]) !== self::VERSION) {
            throw new RuntimeException('Value is not a MessagePack payload.');
        }
        $flags = \ord($value[3]);
        if (($flags & ~self::DEFLATED) !== 0) {
            throw new RuntimeException('MessagePack payload carries unknown flags.');
        }

        $payload = substr($value, 4);
        if ($flags & self::DEFLATED) {
            $payload = self::guarded(static fn (): string|false => gzuncompress($payload, self::MAX_INFLATED));
            if ($payload === false) {
                throw new RuntimeException('MessagePack payload does not inflate.');
            }
        }

        // The extension warns on malformed input and returns false or null,
        // which a stored false or null could not be told apart from.
        return self::guarded(static fn (): mixed => msgpack_unpack($payload));
    }

    /**
     * Runs $call with its warnings thrown.
     *
     * @template T
     *
     * @param  callable(): T  $call
     * @return T
     */
    private static function guarded(callable $call): mixed
    {
        set_error_handler(static fn (int $severity, string $message): never => throw new RuntimeException($message));
        try {
            return $call();
        } finally {
            restore_error_handler();
        }
    }
}
