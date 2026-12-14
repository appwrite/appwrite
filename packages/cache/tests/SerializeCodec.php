<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use RuntimeException;
use Utopia\Cache\Codec;

/**
 * PHP serialize() payloads: text, like JSON, but able to carry references.
 */
final class SerializeCodec implements Codec
{
    public function encode(mixed $value): string
    {
        return \serialize($value);
    }

    public function decode(string $value): mixed
    {
        $decoded = \unserialize($value, ['allowed_classes' => [\stdClass::class]]);
        if ($decoded === false && $value !== \serialize(false)) {
            throw new RuntimeException('Value is not a serialize() payload.');
        }

        return $decoded;
    }
}
