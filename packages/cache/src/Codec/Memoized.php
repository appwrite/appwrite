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
 * A payload is kept the second time it is read, so payloads read once cost only a hash. Kept payloads are bounded
 * by their total size in bytes, and the decoded values they map to take several times that; the oldest are
 * dropped first. Payloads below the minimum size are not kept, as decoding them costs about as much as hashing.
 */
final class Memoized implements Codec
{
    private const int SEEN_LIMIT = 8192;

    /**
     * @var array<string, array{string, mixed}> The payload and its decoded value, by hash of the payload
     */
    private array $kept = [];

    /**
     * @var array<string, bool> Hashes of payloads read once (true) or that cannot be kept (false), oldest first
     */
    private array $seen = [];

    private int $bytes = 0;

    private readonly bool $json;

    public function __construct(
        private readonly Codec $codec,
        private readonly int $minimumBytes = 512,
        private readonly int $maximumBytes = 4 * 1024 * 1024,
    ) {
        $this->json = $codec instanceof Json;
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
            $seen = $this->seen[$hash] ?? null;
            if ($seen !== true) {
                if ($seen === null) {
                    if (\count($this->seen) >= self::SEEN_LIMIT) {
                        unset($this->seen[\array_key_first($this->seen)]);
                    }
                    $this->seen[$hash] = true;
                }

                return $this->codec->decode($value);
            }
        }

        $decoded = $this->codec->decode($value);
        if (! \is_array($decoded) || ! $this->shareable($value, $decoded)) {
            $this->seen[$hash] = false;

            return $decoded;
        }

        unset($this->seen[$hash]);
        if ($kept !== null) {
            unset($this->kept[$hash]);
            $this->bytes -= \strlen($kept[0]);
        }
        while ($this->bytes + $length > $this->maximumBytes && $this->kept !== []) {
            $oldest = \array_key_first($this->kept);
            $this->bytes -= \strlen($this->kept[$oldest][0]);
            unset($this->kept[$oldest]);
        }
        $this->kept[$hash] = [$value, $decoded];
        $this->bytes += $length;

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
