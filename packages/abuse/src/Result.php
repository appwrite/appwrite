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

        return new self(
            $limited,
            $tokens,
            \max(0, (int) \floor($available) - 1),
            (int) \ceil($now + ($tokens - $balance) / $refillRate),
        );
    }
}
