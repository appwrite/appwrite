<?php

declare(strict_types=1);

namespace Utopia\DNS;

use Swoole\Coroutine;
use Utopia\DNS\Batch\Connection;
use Utopia\DNS\Message\Question;

/**
 * Asks many questions at once, over TCP.
 *
 * Each question has a connection of its own: some servers, Cloudflare's among them, close a connection
 * after one answer, so questions cannot share one.
 */
class Batch
{
    /**
     * @param int $concurrency connections open at a time
     * @param bool $recursionDesired set when the servers are resolvers, rather than a zone's own name servers
     *
     * @throws \InvalidArgumentException When $concurrency is not at least 1
     */
    public function __construct(
        private readonly int $concurrency = 10,
        private readonly int $port = 53,
        private readonly bool $recursionDesired = false,
    ) {
        if ($concurrency < 1) {
            throw new \InvalidArgumentException('Concurrency must be at least 1.');
        }
    }

    /**
     * The answer to each question, or why there is none, under the question's key. The first to finish
     * comes first. Once a server times out, its questions not sent yet fail too rather than wait as well.
     *
     * @param array<int, array{string, Question}> $questions server address and question
     * @param float $timeout seconds each question has, from connecting to the full answer
     * @return array<int, Message|\Throwable>
     */
    public function query(array $questions, float $timeout = 5): array
    {
        $results = [];
        $silent = [];

        if (!class_exists(Coroutine::class, false) || Coroutine::getCid() < 0) {
            $this->run($questions, $results, $silent, $timeout, $this->concurrency);

            return $results;
        }

        // Swoole waits for each connection to open, so there each has a coroutine of its own
        $coroutines = [];
        for ($i = min($this->concurrency, \count($questions)); $i > 0; $i--) {
            $coroutines[] = Coroutine::create(function () use (&$questions, &$results, &$silent, $timeout): void {
                $this->run($questions, $results, $silent, $timeout, 1);
            });
        }
        Coroutine::join($coroutines);

        return $results;
    }

    /**
     * Takes questions until none is left, keeping up to $concurrency connections open.
     *
     * @param array<int, array{string, Question}> $questions
     * @param array<int, Message|\Throwable> $results
     * @param array<string, true> $silent servers that timed out
     * @param-out array<int, array{string, Question}> $questions
     * @param-out array<int, Message|\Throwable> $results
     * @param-out array<string, true> $silent
     */
    private function run(array &$questions, array &$results, array &$silent, float $timeout, int $concurrency): void
    {
        /** @var array<int, Connection> $open */
        $open = [];

        while ($questions !== [] || $open !== []) {
            while ($questions !== [] && \count($open) < $concurrency) {
                $key = array_key_first($questions);
                [$server, $question] = $questions[$key];
                unset($questions[$key]);

                $start = microtime(true);
                try {
                    $open[$key] = isset($silent[$server])
                        ? throw new \Exception("{$server} timed out.")
                        : Connection::open($server, $this->port, $question, $timeout, $this->recursionDesired);
                } catch (\Throwable $error) {
                    $results[$key] = $error;
                    // Under Swoole the wait for a connection ends here
                    if (microtime(true) - $start >= $timeout * 0.9) {
                        $silent[$server] = true;
                    }
                }
            }
            if ($open === []) {
                continue;
            }

            $sockets = array_map(fn (Connection $connection): mixed => $connection->socket, $open);
            $write = array_intersect_key($sockets, array_filter($open, fn (Connection $connection): bool => $connection->sending()));
            $read = array_diff_key($sockets, $write);
            $except = null;
            $wait = max(0, min(array_map(fn (Connection $connection): float => $connection->deadline, $open)) - microtime(true));
            @stream_select($read, $write, $except, (int) $wait, (int) (fmod($wait, 1) * 1_000_000));

            foreach ($open as $key => $connection) {
                try {
                    if (isset($write[$key])) {
                        $connection->send();
                    } elseif (isset($read[$key])) {
                        $message = $connection->receive();
                        if ($message instanceof Message) {
                            $results[$key] = $message;
                        }
                    }
                    if (!isset($results[$key]) && microtime(true) >= $connection->deadline) {
                        $silent[$connection->server] = true;
                        throw new \Exception("{$connection->server} timed out.");
                    }
                } catch (\Throwable $error) {
                    $results[$key] = $error;
                }

                if (isset($results[$key])) {
                    $connection->close();
                    unset($open[$key]);
                }
            }
        }
    }
}
