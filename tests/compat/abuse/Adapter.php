<?php

namespace Tests\Compat\Abuse;

use Utopia\Abuse\Result;

final class Adapter implements \Tests\Compat\Adapter, \Tests\Compat\Benchmarks
{
    public function operations(): array
    {
        return [
            'result.window' => static fn (array $args) => array_values((array) Result::window(...$args)),
            'result.bucket' => static fn (array $args) => array_values((array) Result::bucket(...$args)),
        ];
    }

    public function benchmarks(): array
    {
        return [
            'fixed' => ['Compute a fixed window verdict below the limit',
                static fn () => static fn () => Result::window(3, 1, 960, 60)],
            'sliding' => ['Compute a sliding window verdict at the limit',
                static fn () => static fn () => Result::window(3, 3, 960, 60)],
            'bucket' => ['Compute a token bucket verdict after a fractional refill',
                static fn () => static fn () => Result::bucket(2, 0.1, 1.5, 1000.0, true)],
        ];
    }
}
