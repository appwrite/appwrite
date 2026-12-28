<?php

declare(strict_types=1);

namespace Tests\Unit\Locking;

use Appwrite\Locking\Locks;
use Utopia\Pools\Group;

/**
 * Takes no lock and counts the calls. Runs each callback at once, or hands the call to `$take`
 * when a test needs to record keys or report contention.
 */
final class FakeLocks extends Locks
{
    public int $taken = 0;

    /**
     * @param (\Closure(string, int, callable, float): mixed)|null $take
     */
    public function __construct(private readonly ?\Closure $take = null)
    {
        parent::__construct(new Group());
    }

    public function withLock(string $key, int $ttl, callable $callback, float $timeout = 0.0): mixed
    {
        $this->taken++;

        return $this->take === null ? $callback() : ($this->take)($key, $ttl, $callback, $timeout);
    }
}
