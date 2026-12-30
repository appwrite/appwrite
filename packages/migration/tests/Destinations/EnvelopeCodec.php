<?php

declare(strict_types=1);

namespace Utopia\Migration\Tests\Destinations;

use Utopia\Database\Filter\Codec;

/** Stores a value in a readable envelope, so a test can tell an encoded value from a raw one. */
final class EnvelopeCodec implements Codec
{
    #[\Override]
    public function name(): string
    {
        return 'encrypt';
    }

    #[\Override]
    public function encode(mixed $value): string
    {
        return \json_encode(['data' => \base64_encode((string) $value)], JSON_THROW_ON_ERROR);
    }

    #[\Override]
    public function decode(mixed $value): ?string
    {
        if ($value === null) {
            return null;
        }

        return (string) \base64_decode(\json_decode((string) $value, true, flags: JSON_THROW_ON_ERROR)['data'], true);
    }
}
