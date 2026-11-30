<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Tests\Unit\Event\MockPublisher;
use Utopia\Queue\Queue;

/**
 * Records what is published and runs an observer right before each message, to see the writes made before it.
 */
final class ObservedPublisher extends MockPublisher
{
    /**
     * @param \Closure(array<string, mixed>): void $observer
     */
    public function __construct(private \Closure $observer)
    {
    }

    #[\Override]
    public function publish(Queue $queue, array $payload): bool
    {
        ($this->observer)($payload);

        return parent::publish($queue, $payload);
    }
}
