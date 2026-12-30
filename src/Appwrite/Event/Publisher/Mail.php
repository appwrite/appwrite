<?php

namespace Appwrite\Event\Publisher;

use Appwrite\Encryption\Envelope;
use Appwrite\Event\Message\Mail as MailMessage;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Queue\Queue;

readonly class Mail extends Base
{
    public function __construct(
        Publisher $publisher,
        protected Queue $queue
    ) {
        parent::__construct($publisher);
    }

    public function enqueue(MailMessage $message, ?Queue $queue = null): string|bool
    {
        return $this->publisher->publish($queue ?? $this->queue, self::seal($message->toArray()));
    }

    /**
     * The payload with the fields that carry credentials (SMTP password, one-time codes, sign-in links) encrypted in
     * `sealed`. The mails worker puts them back.
     *
     * @param array<string, mixed> $payload
     * @return array<string, mixed>
     */
    private static function seal(array $payload): array
    {
        $fields = [];
        foreach (['smtp', 'variables', 'headers'] as $field) {
            if (!empty($payload[$field])) {
                $fields[$field] = $payload[$field];
                $payload[$field] = [];
            }
        }
        if ($fields !== []) {
            $payload['sealed'] = Envelope::seal(\json_encode($fields, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION));
        }

        return $payload;
    }

    public function getSize(bool $failed = false, ?Queue $queue = null): int
    {
        return $this->getQueueSize($queue ?? $this->queue, $failed);
    }
}
