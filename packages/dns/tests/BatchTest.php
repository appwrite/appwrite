<?php

declare(strict_types=1);

namespace Utopia\DNS\Tests;

use PHPUnit\Framework\TestCase;
use Utopia\DNS\Batch;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Question;
use Utopia\DNS\Message\Record;

final class BatchTest extends TestCase
{
    public function testAQuietServerCostsOneTimeoutHoweverManyQuestionsItHas(): void
    {
        // Connections are accepted by the system, and nothing ever answers
        $server = stream_socket_server('tcp://127.0.0.1:0');
        $this->assertNotFalse($server);

        $start = microtime(true);
        $results = new Batch(concurrency: 2, port: $this->port($server))->query(
            array_fill(0, 10, ['127.0.0.1', new Question('example.com', Record::TYPE_A)]),
            timeout: 0.2,
        );

        $this->assertCount(10, $results);
        $this->assertContainsOnlyInstancesOf(\Exception::class, $results);
        $this->assertLessThan(0.6, microtime(true) - $start);
    }

    public function testAClosedPortFailsWithoutWaiting(): void
    {
        $server = stream_socket_server('tcp://127.0.0.1:0');
        $this->assertNotFalse($server);
        $port = $this->port($server);
        fclose($server);

        $start = microtime(true);
        $results = new Batch(port: $port)->query([7 => ['127.0.0.1', new Question('example.com', Record::TYPE_A)]]);

        $this->assertInstanceOf(\Exception::class, $results[7]);
        $this->assertLessThan(1, microtime(true) - $start);
    }

    public function testRecursionIsAskedForOnlyWhenDesired(): void
    {
        $server = stream_socket_server('tcp://127.0.0.1:0');
        $this->assertNotFalse($server);

        foreach ([true, false] as $desired) {
            new Batch(port: $this->port($server), recursionDesired: $desired)->query(
                [['127.0.0.1', new Question('example.com', Record::TYPE_MX)]],
                timeout: 0.1,
            );

            $connection = stream_socket_accept($server, 1);
            $this->assertNotFalse($connection);
            // The length prefix, then the query
            $query = Message::decode(substr((string) fread($connection, 512), 2));
            $this->assertSame($desired, $query->header->recursionDesired);
        }
    }

    public function testConcurrencyMustBePositive(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        new Batch(concurrency: 0);
    }

    /**
     * @param resource $server
     */
    private function port($server): int
    {
        return (int) substr((string) strrchr((string) stream_socket_get_name($server, false), ':'), 1);
    }
}
