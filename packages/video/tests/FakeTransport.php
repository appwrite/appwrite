<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use Utopia\Video\Exception\Runtime;
use Utopia\Video\Transport;

/**
 * A licence server that answers the same thing every time, and remembers what
 * it was asked.
 */
final class FakeTransport implements Transport
{
    /** @var list<array{url: string, body: string, headers: array<string, string>}> */
    public array $sent = [];

    public function __construct(
        private readonly string $answer = '',
        private readonly ?Runtime $failure = null,
    ) {
    }

    public function post(string $url, string $body, array $headers = []): string
    {
        $this->sent[] = ['url' => $url, 'body' => $body, 'headers' => $headers];

        if ($this->failure instanceof \Utopia\Video\Exception\Runtime) {
            throw $this->failure;
        }

        return $this->answer;
    }
}
