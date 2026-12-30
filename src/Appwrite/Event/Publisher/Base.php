<?php

namespace Appwrite\Event\Publisher;

use Appwrite\Event\Message\Base as BaseMessage;
use Appwrite\Event\Message\TraceContext;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Queue\Queue;
use Utopia\Span\Span;

readonly class Base
{
    public function __construct(
        protected Publisher $publisher
    ) {
    }

    /**
     * Publish a message to the queue, with the trace of the current span for the job to continue
     */
    public function publish(Queue $queue, BaseMessage $message): string|bool
    {
        $payload = $message->toArray() + TraceContext::fromSpan(Span::current())->toArray();

        return $this->publisher->publish($queue, $payload);
    }

    /**
     * Get the size of a queue
     */
    public function getQueueSize(Queue $queue, bool $failed = false): int
    {
        return $this->publisher->getQueueSize($queue, $failed);
    }

    /**
     * Get how long, in seconds, the oldest waiting message of a queue has waited
     */
    public function getQueueAge(Queue $queue): int
    {
        return $this->publisher->getQueueAge($queue);
    }
}
