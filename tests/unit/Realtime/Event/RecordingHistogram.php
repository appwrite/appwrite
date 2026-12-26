<?php

declare(strict_types=1);

namespace Tests\Unit\Realtime\Event;

use Utopia\Telemetry\Histogram;

/** Keeps each recorded value and its attributes. */
final class RecordingHistogram extends Histogram
{
    /** @var list<float|int> */
    public array $recorded = [];

    /** @var list<iterable<string, mixed>> */
    public array $attributes = [];

    public function record(float|int $amount, iterable $attributes = []): void
    {
        $this->recorded[] = $amount;
        $this->attributes[] = $attributes;
    }
}
