<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use RuntimeException;
use Utopia\Cache\Codec;

/**
 * Writes serialize() payloads, but decodes it with an open stream added to the value: a codec whose values hold a resource.
 */
final readonly class StreamCodec implements Codec
{
    private SerializeCodec $inner;

    public function __construct()
    {
        $this->inner = new SerializeCodec();
    }

    public function encode(mixed $value): string
    {
        return $this->inner->encode($value);
    }

    public function decode(string $value): mixed
    {
        $decoded = $this->inner->decode($value);
        if (\is_array($decoded)) {
            $decoded['stream'] = \fopen('php://memory', 'r+') ?: throw new RuntimeException('Could not open a stream.');
        }

        return $decoded;
    }
}
