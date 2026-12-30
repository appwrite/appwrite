<?php

declare(strict_types=1);

namespace Utopia\Migration\Tests\Destinations;

use Utopia\Database\Filter\Codec;

/** Stores a value in a readable envelope, so a test can tell an encoded value from a raw one. */
final class EnvelopeCodec implements Codec
{
    public const string PREFIX = 'envelope:';

    #[\Override]
    public function name(): string
    {
        return 'encrypt';
    }

    #[\Override]
    public function encode(mixed $value): mixed
    {
        return \is_string($value) ? self::PREFIX . \base64_encode($value) : $value;
    }

    #[\Override]
    public function decode(mixed $value): mixed
    {
        if ($value === null) {
            return null;
        }
        if (!\is_string($value) || !\str_starts_with($value, self::PREFIX)) {
            throw new \RuntimeException('The stored value is not an envelope.');
        }

        return \base64_decode(\substr($value, \strlen(self::PREFIX)), true);
    }
}
