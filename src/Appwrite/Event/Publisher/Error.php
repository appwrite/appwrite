<?php

namespace Appwrite\Event\Publisher;

use Appwrite\Event\Message\Error as ErrorMessage;
use Utopia\Console\Console;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Queue\Queue;
use Utopia\System\System;

readonly class Error extends Base
{
    public function __construct(
        Publisher $publisher,
        protected Queue $queue
    ) {
        parent::__construct($publisher);
    }

    public function enqueue(ErrorMessage $message): string|bool
    {
        if (System::getEnv('_APP_ERRORS', 'enabled') !== 'enabled') {
            return false;
        }

        try {
            return $this->publish($this->queue, $message);
        } catch (\Throwable $error) {
            // Without the error's message, which may quote the event.
            Console::error('[Errors] Failed to publish an error event: ' . $error::class);
            return false;
        }
    }

    public function getSize(bool $failed = false): int
    {
        return $this->getQueueSize($this->queue, $failed);
    }
}
