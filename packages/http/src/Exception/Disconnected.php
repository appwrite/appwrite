<?php

declare(strict_types=1);

namespace Utopia\Http\Exception;

use Utopia\Http\Exception;

/**
 * The client closed the connection before the response was written.
 */
class Disconnected extends Exception
{
    public function __construct(string $message = 'Client closed the connection.', ?\Throwable $previous = null)
    {
        // 499 is the de facto status for a request the client abandoned.
        parent::__construct($message, 499, $previous);
    }
}
