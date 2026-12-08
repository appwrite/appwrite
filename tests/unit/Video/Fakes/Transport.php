<?php

declare(strict_types=1);

namespace Tests\Unit\Video\Fakes;

use Utopia\Video\Transport as Seam;

/**
 * A licence server that answers the same thing every time and remembers what
 * it was asked.
 */
final class Transport implements Seam
{
    /** @var list<array{url: string, body: string, headers: array<string, string>}> */
    public array $sent = [];

    public function __construct(private readonly string $answer = '')
    {
    }

    public function post(string $url, string $body, array $headers = []): string
    {
        $this->sent[] = ['url' => $url, 'body' => $body, 'headers' => $headers];

        return $this->answer;
    }
}
