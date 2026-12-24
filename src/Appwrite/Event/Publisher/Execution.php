<?php

namespace Appwrite\Event\Publisher;

use Appwrite\Event\Message\Execution as ExecutionMessage;
use Appwrite\Event\Message\ExecutionCancelled as ExecutionCancelledMessage;
use Appwrite\Event\Message\Executions as ExecutionsMessage;
use Utopia\Console\Console;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Queue\Queue;

readonly class Execution extends Base
{
    public function __construct(
        Publisher $publisher,
        protected Queue $queue
    ) {
        parent::__construct($publisher);
    }

    public function enqueue(ExecutionMessage|ExecutionCancelledMessage|ExecutionsMessage $message): string|bool
    {
        try {
            return $this->publish($this->queue, $message);
        } catch (\Throwable $error) {
            // Without the error's message, which may quote the execution.
            Console::error('[Executions] Failed to publish an execution message: ' . $error::class);
            throw $error;
        }
    }

    public function getSize(bool $failed = false): int
    {
        return $this->getQueueSize($this->queue, $failed);
    }
}
