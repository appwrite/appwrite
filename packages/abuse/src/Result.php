<?php

namespace Utopia\Abuse;

final readonly class Result
{
    public function __construct(
        public bool $limited,
        public int $limit,
        public int $remaining,
        public int $reset,
    ) {
    }

    /** @internal Count before the current fixed or sliding window request. */
    public static function window(int $limit, int $used, int $window, int $seconds): self
    {
        return new self($used >= $limit, $limit, \max(0, $limit - $used - 1), $window + $seconds);
    }

    /** @internal Balance before the current token bucket request. */
    public static function bucket(int $tokens, float $refillRate, float $available, float $now, bool $consumed): self
    {
        $limited = $available < 1;
        $balance = $consumed && !$limited ? $available - 1 : $available;

        // A full bucket can round up to 2^63 and a slow refill can exceed the timestamp range.
        $whole = $limited ? 0 : ($available >= PHP_INT_MAX ? PHP_INT_MAX : (int) $available);
        $reset = \ceil($now + ($tokens - $balance) / $refillRate);

        return new self(
            $limited,
            $tokens,
            \max(0, $whole - 1),
            $reset >= PHP_INT_MAX ? PHP_INT_MAX : (int) \max(PHP_INT_MIN, $reset),
        );
    }
}
