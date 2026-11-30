<?php

declare(strict_types=1);

namespace Utopia\Cache\Codec;

use ReflectionReference;
use Utopia\Cache\Codec;

/**
 * Wraps a codec and hands back the value it last decoded from the same bytes, instead of decoding them again.
 *
 * A hit needs the stored payload to be byte for byte the one read, so it can never return a stale value: a
 * rewritten entry has new bytes and decodes afresh. Only values made of scalars and arrays are kept. PHP arrays
 * are copied on write, so a caller changing its copy never changes the kept one; objects and references would
 * be shared, so a value holding either is never kept.
 *
 * A payload is kept once it has been read a given number of times, so payloads read fewer times cost only a hash.
 * Keeping one checks its value for objects and references: nearly free for JSON, whose payloads show their only
 * objects as `{}` and have no references, but about as costly as decoding for other codecs, which therefore wait
 * for more reads. What is kept is bounded by
 * the memory it takes, each payload counted with the memory its decode allocated (about 6 times the payload for
 * JSON and 11 times for igbinary); the oldest are dropped first. The bound holds per instance, so per worker for a
 * codec built once per worker. Payloads below the minimum size are never kept. For JSON that is 512 bytes, below
 * which decoding costs about as much as hashing. Other codecs decode small payloads so cheaply that keeping them
 * pays off only when they are read many times, so they default to 1.5 KB: about the size of a collection definition
 * with 20 attributes in igbinary, and above a typical document.
 */
final class Memoized implements Codec
{
    private const int SEEN_LIMIT = 8192;

    private const int NEVER = -1;

    /**
     * @var array<string, array{string, mixed, int}> The payload, its decoded value and the memory both take, by hash
     *                                             of the payload
     */
    private array $kept = [];

    /**
     * @var array<string, int> Reads of payloads not kept yet, or NEVER for those that cannot be, by hash, oldest
     *                         first
     */
    private array $seen = [];

    private int $bytes = 0;

    private readonly bool $json;

    private readonly int $minimumBytes;

    private readonly int $keepAfter;

    /**
     * @param  int|null  $minimumBytes  smallest payload kept: 512 bytes for Json, 1.5 KB for other codecs by default
     * @param  int|null  $keepAfter  reads of a payload before it is kept: 2 for Json, 4 for other codecs by default
     */
    public function __construct(
        private readonly Codec $codec,
        ?int $minimumBytes = null,
        private readonly int $maximumBytes = 8 * 1024 * 1024,
        ?int $keepAfter = null,
    ) {
        $this->json = $codec instanceof Json;
        $this->minimumBytes = $minimumBytes ?? ($this->json ? 512 : 1536);
        $this->keepAfter = \max(1, $keepAfter ?? ($this->json ? 2 : 4));
    }

    public function encode(mixed $value): string
    {
        return $this->codec->encode($value);
    }

    public function decode(string $value): mixed
    {
        $length = \strlen($value);
        if ($length < $this->minimumBytes || $length > $this->maximumBytes) {
            return $this->codec->decode($value);
        }

        $hash = \hash('xxh3', $value);
        $kept = $this->kept[$hash] ?? null;
        if ($kept !== null && $kept[0] === $value) {
            return $kept[1];
        }

        if ($kept === null) {
            $reads = $this->seen[$hash] ?? 0;
            if ($reads === self::NEVER) {
                return $this->codec->decode($value);
            }
            if ($reads + 1 < $this->keepAfter) {
                if ($reads === 0 && \count($this->seen) >= self::SEEN_LIMIT) {
                    unset($this->seen[\array_key_first($this->seen)]);
                }
                $this->seen[$hash] = $reads + 1;

                return $this->codec->decode($value);
            }
        }

        $before = \memory_get_usage();
        $decoded = $this->codec->decode($value);
        $size = $length + \max(0, \memory_get_usage() - $before);
        if (! \is_array($decoded) || ! $this->shareable($value, $decoded) || $size > $this->maximumBytes) {
            $this->seen[$hash] = self::NEVER;

            return $decoded;
        }

        unset($this->seen[$hash]);
        if ($kept !== null) {
            unset($this->kept[$hash]);
            $this->bytes -= $kept[2];
        }
        while ($this->bytes + $size > $this->maximumBytes && $this->kept !== []) {
            $oldest = \array_key_first($this->kept);
            $this->bytes -= $this->kept[$oldest][2];
            unset($this->kept[$oldest]);
        }
        $this->kept[$hash] = [$value, $decoded, $size];
        $this->bytes += $size;

        return $decoded;
    }

    /**
     * @param  array<mixed>  $decoded
     */
    private function shareable(string $payload, array $decoded): bool
    {
        // Json decodes every object but an empty one to an array, and has no references.
        if ($this->json) {
            return \preg_match('/\{\s*\}/', $payload) === 0;
        }

        return self::plain($decoded);
    }

    /**
     * @param  array<mixed>  $value
     */
    private static function plain(array $value): bool
    {
        foreach ($value as $key => $item) {
            if (\is_object($item) || ReflectionReference::fromArrayElement($value, $key) instanceof ReflectionReference) {
                return false;
            }
            if (\is_array($item) && ! self::plain($item)) {
                return false;
            }
        }

        return true;
    }
}
