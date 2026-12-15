<?php

namespace Utopia\Migration;

/**
 * A provider's rate limit outlasted the source's own waiting. Thrown out of the
 * transfer rather than recorded, so the caller can save the source's cursors and
 * run the migration again after {@see getRetryAfter()} seconds.
 */
class RateLimitedException extends Exception
{
    public function __construct(
        string $resourceName,
        string $resourceGroup,
        string $message,
        private readonly int $retryAfter,
        ?\Throwable $previous = null,
    ) {
        parent::__construct($resourceName, $resourceGroup, message: $message, code: self::CODE_RATE_LIMITED, previous: $previous);
    }

    public function getRetryAfter(): int
    {
        return $this->retryAfter;
    }
}
