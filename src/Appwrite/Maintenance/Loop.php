<?php

namespace Appwrite\Maintenance;

use Utopia\Schedule\Clock;
use Utopia\Schedule\Clock\System as SystemClock;
use Utopia\Schedule\Occurrence;
use Utopia\Schedule\Scheduler;
use Utopia\Schedule\Store;

/**
 * One replica's scheduler, publishing maintenance until stopped. A stop lets the running tick finish, then the
 * scheduler releases its claim, so a standby takes over on its next tick instead of waiting out the lease.
 */
final class Loop
{
    private bool $stopped = false;

    private ?Scheduler $scheduler = null;

    /**
     * @param \Closure(Store): Scheduler $factory builds the scheduler for a store connection with a stable leader token
     * @param \Closure(list<Occurrence>): void $handler handles each due batch
     */
    public function __construct(
        private readonly \Closure $factory,
        private readonly \Closure $handler,
        private readonly Clock $clock = new SystemClock(),
    ) {
    }

    /**
     * Publish from $store's claim until stopped, or until a failure, which propagates.
     */
    public function run(Store $store): void
    {
        if ($this->stopped) {
            return;
        }

        $this->scheduler = ($this->factory)($store);

        try {
            $this->scheduler->run($this->handler);
        } finally {
            $this->scheduler = null;
        }
    }

    public function stop(): void
    {
        $this->stopped = true;
        $this->scheduler?->stop();
    }

    /**
     * Wait before running again, a second at a time, so a stop ends the wait instead of outlasting the grace period.
     */
    public function pause(int $seconds): void
    {
        for ($waited = 0; $waited < $seconds && !$this->stopped; $waited++) {
            $this->clock->sleep(1);
        }
    }

    public function stopped(): bool
    {
        return $this->stopped;
    }
}
