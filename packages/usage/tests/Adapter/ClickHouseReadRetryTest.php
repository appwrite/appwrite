<?php

namespace Utopia\Usage\Tests\Adapter;

use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use RuntimeException;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;
use Utopia\Usage\Adapter\ClickHouse;
use Utopia\Usage\Usage;

/**
 * A pooled keep-alive connection that the server closed while idle fails its
 * next request with "Connection reset by peer" before anything is sent.
 */
class ClickHouseReadRetryTest extends TestCase
{
    public function testAReadWhoseConnectionWasResetIsSentAgain(): void
    {
        $server = $this->server(resets: 1);
        $adapter = $this->adapter($server);

        $this->assertSame([], $adapter->getInsertedAtBacklog(Usage::TYPE_EVENT));
        $this->assertSame(3, $adapter->getConnectionStats()['request_count'], 'The retried send is counted as a request');

        $this->assertSame(1, $server->resets);
        $this->assertSame(3, \count($server->bodies), 'The reset read is sent again, then the backlog read follows');
        $this->assertSame($this->withoutBoundary($server->bodies[0]), $this->withoutBoundary($server->bodies[1]), 'The retry sends the same statement and parameters');
    }

    public function testAReadThatFailsTwiceIsReported(): void
    {
        $server = $this->server(resets: 2);

        try {
            $this->adapter($server)->getInsertedAtBacklog(Usage::TYPE_EVENT);
            $this->fail('A read that failed twice was not reported');
        } catch (\Exception $error) {
            $this->assertStringContainsString('Connection reset by peer', $error->getMessage());
        }

        $this->assertSame(2, \count($server->bodies), 'One retry, no more');
    }

    public function testAReadThatTimesOutIsNotSentAgain(): void
    {
        $server = $this->server(1, 'Operation timed out after 30000 milliseconds with 0 bytes received');

        try {
            $this->adapter($server)->getInsertedAtBacklog(Usage::TYPE_EVENT);
            $this->fail('A read that timed out was reported as answered');
        } catch (\Exception $error) {
            $this->assertStringContainsString('timed out', $error->getMessage());
        }

        $this->assertCount(1, $server->bodies, 'A read that timed out was sent again, doubling the load on a slow server');
    }

    public function testAWriteWhoseConnectionWasResetIsNotSentAgain(): void
    {
        $server = $this->server(resets: 1);

        try {
            $this->adapter($server)->materializeInsertedAt(Usage::TYPE_EVENT, '202611');
            $this->fail('A failed write was not reported');
        } catch (\Exception $error) {
            $this->assertStringContainsString('Connection reset by peer', $error->getMessage());
        }

        $this->assertSame(1, \count($server->bodies), 'A write that may have run is never sent twice');
    }

    private function adapter(ClientInterface $client): ClickHouse
    {
        return new ClickHouse('clickhouse', 'default', 'clickhouse', client: $client, namespace: 'retry', database: 'default', sharedTables: true);
    }

    private function withoutBoundary(string $body): string
    {
        $boundary = \strtok($body, "\r\n");

        return \str_replace((string) $boundary, '', $body);
    }

    private function server(int $resets, string $message = 'Connection reset by peer'): ResettingServer
    {
        return new ResettingServer($resets, $message);
    }
}

final class ResettingServer implements ClientInterface
{
    public int $resets = 0;

    /** @var list<string> */
    public array $bodies = [];

    public function __construct(private int $failures, private readonly string $message = 'Connection reset by peer')
    {
    }

    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $body = (string) $request->getBody();
        $this->bodies[] = $body;
        if ($this->failures > 0) {
            $this->failures--;
            $this->resets++;
            throw new RuntimeException($this->message);
        }
        $rows = \str_contains($body, 'FROM system.columns')
            ? [['name' => 'insertedAt', 'type' => "DateTime64(3, 'UTC')", 'codec' => 'CODEC(Delta(4), LZ4)']]
            : [];

        return new Response(200, 'OK', new Stream((string) \json_encode(['data' => $rows])));
    }
}
