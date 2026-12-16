<?php

declare(strict_types=1);

namespace Utopia\Cache\Tests;

use Utopia\Cache\Codec;

final class CountingCodec implements Codec
{
    public int $decodes = 0;

    public function __construct(private readonly Codec $codec)
    {
    }

    public function encode(mixed $value): string
    {
        return $this->codec->encode($value);
    }

    public function decode(string $value): mixed
    {
        $this->decodes++;

        return $this->codec->decode($value);
    }
}
