<?php

declare(strict_types=1);

namespace Tests\Unit\Realtime\Event;

use Utopia\Telemetry\Histogram;

/** Fails every record, like a broken telemetry exporter. */
final class ThrowingHistogram extends Histogram
{
    public function record(float|int $amount, iterable $attributes = []): void
    {
        throw new \RuntimeException('telemetry unavailable');
    }
}
