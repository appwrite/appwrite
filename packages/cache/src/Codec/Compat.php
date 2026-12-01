<?php

declare(strict_types=1);

namespace Utopia\Cache\Codec;

use RuntimeException;
use Utopia\Cache\Codec;

/**
 * Reads either encoding, writes one of them.
 *
 * A cache that switches codecs outright turns every stored entry into a miss
 * at once, and on a busy cache that is every request falling through to the
 * database together. Reading both lets the writer change while the entries
 * written before it are still served, and they age out on their own TTL.
 */
final class Compat implements Codec
{
    /** igbinary's header: a NUL byte and the format version, currently 2. */
    private const string IGBINARY_MAGIC = "\x00\x00\x00\x02";

    private readonly Json $json;
    private ?Igbinary $igbinary;

    public function __construct(private readonly Json|Igbinary $writer = new Json())
    {
        $this->json = $writer instanceof Json ? $writer : new Json();
        $this->igbinary = $writer instanceof Igbinary ? $writer : null;
    }

    public function encode(mixed $value): string
    {
        return $this->writer->encode($value);
    }

    public function decode(string $value): mixed
    {
        return $this->codecFor($value)->decode($value);
    }

    /**
     * Pick a reader from the leading bytes.
     *
     * The two formats cannot be confused: an igbinary payload opens with a
     * NUL, which no JSON document may contain at all, let alone begin with.
     */
    private function codecFor(string $value): Codec
    {
        if (str_starts_with($value, self::IGBINARY_MAGIC)) {
            return $this->igbinary ??= new Igbinary();
        }

        if ($value !== '' && $value[0] === "\x00") {
            throw new RuntimeException('Value carries an unsupported igbinary format version.');
        }

        return $this->json;
    }
}
