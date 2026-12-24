<?php

namespace Appwrite\Maintenance;

/**
 * How a period is split into slices: every project of a cohort is maintained once per period, one slice per interval.
 *
 * Periods under two intervals give a single slot, so each run reaches every project of the cohort.
 */
final readonly class Cycle
{
    public const int INTERVAL = 300;

    /**
     * The scheduler's schedule.lag gauge reads how far a window start trails "now", so it reads one tick at rest. A
     * one-second tick keeps it reporting real delay; slots still come once per interval from the trigger.
     */
    public const int TICK = 1;

    /**
     * How long a crashed leader holds the claim: a stopped one releases it. Well above a tick and a catch-up burst.
     */
    public const int LEASE = 60;

    public int $period;

    public int $interval;

    public int $slots;

    /**
     * @throws \InvalidArgumentException when the period is under one second
     */
    public function __construct(int $period)
    {
        if ($period < 1) {
            throw new \InvalidArgumentException('Maintenance period must be at least 1 second, got ' . $period);
        }

        $this->period = $period;
        $this->interval = \min(self::INTERVAL, $period);
        $this->slots = \intdiv($period, $this->interval);
    }

    /**
     * @throws \InvalidArgumentException when the value is not a whole number of seconds of at least 1
     */
    public static function parse(string $period): self
    {
        $seconds = \filter_var($period, FILTER_VALIDATE_INT);
        if ($seconds === false) {
            throw new \InvalidArgumentException('Maintenance period must be a whole number of seconds, got "' . $period . '"');
        }

        return new self($seconds);
    }

    /**
     * Seconds until the slots come round again.
     */
    public function seconds(): int
    {
        return $this->slots * $this->interval;
    }
}
