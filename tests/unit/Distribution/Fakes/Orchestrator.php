<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Client\Exception\TimeoutException;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

/**
 * A jobs service that answers every request with the status set for its
 * method and records what it was sent. Every job it is asked about is running.
 */
final class Orchestrator implements ClientInterface
{
    /**
     * A status that answers nothing: the client times out.
     */
    public const int TIMEOUT = 0;

    /** @var list<RequestInterface> */
    public array $requests = [];

    /**
     * @param array<string, int> $statuses Method => status; anything unset succeeds
     * @param ?\Closure(RequestInterface): void $observer Sees each request as it arrives
     */
    public function __construct(private array $statuses = [], private ?\Closure $observer = null)
    {
    }

    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $this->requests[] = $request;
        if ($this->observer !== null) {
            ($this->observer)($request);
        }
        $status = $this->statuses[$request->getMethod()] ?? 200;

        if ($status === self::TIMEOUT) {
            throw new TimeoutException($request, 'Request timed out');
        }

        if ($status >= 300) {
            return new Response($status, body: new Stream((string) \json_encode(['error' => 'Request failed with status ' . $status])));
        }

        if ($request->getMethod() === 'POST') {
            $job = \json_decode((string) $request->getBody(), true);

            return new Response(202, body: new Stream((string) \json_encode(['id' => $job['id'] ?? '', 'status' => 'accepted'])));
        }

        if ($request->getMethod() === 'GET') {
            $path = $request->getUri()->getPath();

            return new Response(200, body: new Stream((string) \json_encode(['id' => \rawurldecode(\substr($path, \strrpos($path, '/') + 1)), 'status' => 'running'])));
        }

        return new Response(204);
    }

    /**
     * @return array<string, mixed>
     */
    public function job(): array
    {
        foreach ($this->requests as $request) {
            if ($request->getMethod() === 'POST' && $request->getUri()->getPath() === '/v1/jobs') {
                return \json_decode((string) $request->getBody(), true);
            }
        }

        return [];
    }
}
