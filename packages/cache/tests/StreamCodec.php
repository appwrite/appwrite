<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use RuntimeException;
use Utopia\Cache\Codec;
use Utopia\Cache\Codec\Json;

/**
 * Writes JSON, but decodes it with an open stream added to the value: a codec whose values hold a resource.
 */
final readonly class StreamCodec implements Codec
{
    private Json $json;

    public function __construct()
    {
        $this->json = new Json();
    }

    public function encode(mixed $value): string
    {
        return $this->json->encode($value);
    }

    public function decode(string $value): mixed
    {
        $decoded = $this->json->decode($value);
        if (\is_array($decoded)) {
            $decoded['stream'] = \fopen('php://memory', 'r+') ?: throw new RuntimeException('Could not open a stream.');
        }

        return $decoded;
    }
}
