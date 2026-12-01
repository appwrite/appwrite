<?php

// Registered by the utopia PHP extension (crates/extension in appwrite/appwrite). This file only
// declares the class for static analysis and editors; it is never loaded.

namespace Utopia\Balancer;

use Utopia\Telemetry\Adapter as Telemetry;
use Utopia\Telemetry\Histogram;

class Group
{
    /**
     * @var Balancer[]
     */
    protected array $balancers = [];

    private Histogram $runHistogram;

    public function __construct(private ?string $name = null)
    {
    }

    /**
     * Records each run's duration in the adapter's `balancer.run.duration` histogram, in seconds.
     */
    public function setTelemetry(Telemetry $telemetry): void
    {
    }

    public function add(Balancer $balancer): self
    {
    }

    /**
     * Every option of every balancer, in the order the balancers were added.
     *
     * @return Option[]
     */
    public function getOptions(): array
    {
    }

    /**
     * The first option a balancer picks, trying them in the order they were added, or null.
     */
    public function run(): ?Option
    {
    }
}
