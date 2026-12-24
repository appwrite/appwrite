<?php

declare(strict_types=1);

namespace Tests\Unit\Locking;

use Appwrite\Locking\Locks;
use Utopia\Pools\Group;

/**
 * Runs each callback at once, without a lock, and counts them.
 */
final class FakeLocks extends Locks
{
    public int $taken = 0;

    public function __construct()
    {
        parent::__construct(new Group());
    }

    public function withLock(string $key, int $ttl, callable $callback, float $timeout = 0.0): mixed
    {
        $this->taken++;

        return $callback();
    }
}
