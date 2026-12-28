<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use Utopia\Cache\Codec;
use Utopia\Cache\Codec\Json;

/**
 * Writes JSON, but decodes it with two of the decoded value's fields bound by reference: a codec whose payloads
 * start like JSON without decoding the way Json does.
 */
final readonly class ReferencingJsonCodec implements Codec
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
        if (\is_array($decoded) && \array_key_exists('left', $decoded)) {
            $decoded['right'] = &$decoded['left'];
        }

        return $decoded;
    }
}
