<?php

namespace Appwrite\Bus\Events;

use Utopia\Bus\Event;

/**
 * A confirmed email change replaced a user's address. Dispatched after the change
 * commits, so `$user` already holds the new address and `$previous` the old one.
 */
class EmailChanged implements Event
{
    /**
     * @param array<string, mixed> $user
     * @param array<string, mixed> $project
     */
    public function __construct(
        public readonly array $user,
        public readonly array $project,
        public readonly string $previous,
        public readonly string $locale,
    ) {
    }
}
