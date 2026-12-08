<?php

declare(strict_types=1);

namespace Utopia\WebSocket\Tests\E2E;

use PHPUnit\Framework\TestCase;
use Swoole\Coroutine;
use Swoole\Coroutine\Http\Client as HttpClient;
use Swoole\Coroutine\Socket;
use Swoole\WebSocket\Server as NativeServer;
use Utopia\WebSocket\Client;

use function Swoole\Coroutine\run;

final class AdapterTest extends TestCase
{
    private function getWebsocket(string $host, int $port): Client
    {
        return new Client('ws://' . $host . ':' . $port, [
            'timeout' => 10,
        ]);
    }

    public function testSwoole(): void
    {
        $this->testServer('127.0.0.1', 18081);
    }

    public function testWorkerman(): void
    {
        $this->testServer('127.0.0.1', 18082);
    }

    /**
     * @return array<string, array{int, int}>
     */
    public static function closeProvider(): array
    {
        return [
            'swoole going away' => [18081, 1001],
            'swoole policy violation' => [18081, 1008],
            'swoole try again later' => [18081, 1013],
            'swoole private' => [18081, 4000],
            'workerman going away' => [18082, 1001],
            'workerman policy violation' => [18082, 1008],
            'workerman try again later' => [18082, 1013],
            'workerman private' => [18082, 4000],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('closeProvider')]
    public function testCloseSendsCode(int $port, int $code): void
    {
        run(function () use ($port, $code): void {
            $frames = $this->closeOver($port, $code);

            $this->assertSame([0x1, 'close'], $frames[0] ?? null, 'The message sent before the close must arrive first');
            $this->assertSame(0x8, $frames[1][0] ?? null, 'The server must send a close frame, not just drop the connection');
            $this->assertSame(\pack('n', $code), $frames[1][1]);
        });
    }

    /**
     * @return array<string, array{int}>
     */
    public static function invalidCloseProvider(): array
    {
        return [
            'swoole' => [18081],
            'workerman' => [18082],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('invalidCloseProvider')]
    public function testCloseWithoutValidCodeSendsNoFrame(int $port): void
    {
        run(function () use ($port): void {
            // HTTP status codes are not close codes: a frame carrying one is a protocol error.
            $frames = $this->closeOver($port, 401);

            $this->assertSame([[0x1, 'close']], $frames);
        });
    }

    /**
     * Asks the fixture to close the connection with the code and returns every frame the
     * server sent until it closed, as [opcode, payload] pairs. A raw socket, because a
     * WebSocket client answers the close frame, and the server, already gone, resets the
     * connection, which can make the client report the reset instead of the frame.
     *
     * @return list<array{int, string}>
     */
    private function closeOver(int $port, int $code): array
    {
        $socket = new Socket(AF_INET, SOCK_STREAM, IPPROTO_IP);
        $this->assertTrue($socket->connect('127.0.0.1', $port, 5));
        $socket->sendAll(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
            . "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );

        $data = '';
        while (!\str_contains($data, "\r\n\r\n")) {
            $chunk = $socket->recv(65535, 5);
            $this->assertIsString($chunk);
            $this->assertNotSame('', $chunk, 'The server closed during the handshake');
            $data .= $chunk;
        }
        $data = \substr($data, \strpos($data, "\r\n\r\n") + 4);

        // Client frames must be masked; the payload is short enough for a one-byte length.
        $payload = 'close:' . $code;
        $mask = \random_bytes(4);
        $masked = '';
        for ($i = 0; $i < \strlen($payload); $i++) {
            $masked .= $payload[$i] ^ $mask[$i % 4];
        }
        $socket->sendAll("\x81" . \pack('C', 0x80 | \strlen($payload)) . $mask . $masked);

        while (true) {
            $chunk = $socket->recv(65535, 5);
            if (!\is_string($chunk) || $chunk === '') {
                break;
            }
            $data .= $chunk;
        }
        $socket->close();

        // Server frames are unmasked, and the fixture's are all shorter than 126 bytes.
        $frames = [];
        while (\strlen($data) >= 2) {
            $length = \ord($data[1]) & 0x7F;
            $frames[] = [\ord($data[0]) & 0x0F, \substr($data, 2, $length)];
            $data = \substr($data, 2 + $length);
        }

        return $frames;
    }

    public function testSecureSchemeNegotiatesTlsOnNonstandardPort(): void
    {
        run(function (): void {
            $server = new Socket(AF_INET, SOCK_STREAM, IPPROTO_IP);
            $this->assertTrue($server->bind('127.0.0.1', 0));
            $this->assertTrue($server->listen());
            $address = $server->getsockname();
            $this->assertIsArray($address);
            $port = $address['port'];
            $this->assertIsInt($port);

            $received = '';
            Coroutine::create(function () use ($server, &$received): void {
                $connection = $server->accept(5);
                if ($connection instanceof Socket) {
                    $data = $connection->recv(65535, 5);
                    $received = \is_string($data) ? $data : '';
                    $connection->close();
                }
            });

            $client = new Client('wss://127.0.0.1:' . $port, [
                'headers' => ['Authorization' => 'Bearer secret'],
                'timeout' => 2,
            ]);

            try {
                $client->connect();
            } catch (\RuntimeException) {
            }
            $server->close();

            $this->assertNotSame('', $received);
            $this->assertSame("\x16", $received[0], 'Expected a TLS handshake record');
            $this->assertStringNotContainsString('Bearer secret', $received);
        });
    }

    public function testSwooleTimesOutStalledSends(): void
    {
        $this->testPendingSends(false);
    }

    public function testSwooleReleasesSendsAfterPeerClose(): void
    {
        $this->testPendingSends(true);
    }

    public function testSwooleRecoversFromBriefStall(): void
    {
        run(function (): void {
            $client = $this->getWebsocket('127.0.0.1', 18081);
            $http = new HttpClient('127.0.0.1', 18081);
            $http->set(['timeout' => 2]);

            try {
                $client->connect();
                $baseline = $this->getInfo($http);
                $messages = $this->createMessages();
                $this->sendBatch($client, $messages);
                $this->waitForBatch($http, $baseline['batches_sent'] + 1);

                // Resume reading before the send timeout. Every frame must arrive.
                foreach ($messages as $message) {
                    $this->assertSame($message, $client->receive());
                }
                $client->send('ping');
                $this->assertSame('pong', $client->receive());
            } finally {
                $client->close();
                $http->close();
            }
        });
    }

    private function testPendingSends(bool $closePeer): void
    {
        run(function () use ($closePeer): void {
            $slow = $this->connectSlowClient();
            $healthy = $this->getWebsocket('127.0.0.1', 18081);
            $replacement = null;
            $http = new HttpClient('127.0.0.1', 18081);
            $http->set(['timeout' => 2]);

            try {
                $healthy->connect();
                $baseline = $this->getInfo($http);
                $this->sendBatch($slow, $this->createMessages());
                $this->waitForBatch($http, $baseline['batches_sent'] + 1);

                if ($closePeer) {
                    // Close with unread frames and connect another client before
                    // the old sends time out. Its session must stay usable.
                    $slow->close();
                    $replacement = $this->getWebsocket('127.0.0.1', 18081);
                    $replacement->connect();
                    $replacement->send('ping');
                    $this->assertSame('pong', $replacement->receive());
                } else {
                    // Probe for a transport error without draining the output. A
                    // graceful close keeps the socket alive behind queued frames.
                    $ping = NativeServer::pack('ping', WEBSOCKET_OPCODE_TEXT, SWOOLE_WEBSOCKET_FLAG_FIN | SWOOLE_WEBSOCKET_FLAG_MASK);
                    $deadline = microtime(true) + 6;
                    do {
                        Coroutine::sleep(0.05);
                        if ($slow->sendAll($ping, 0.2) === false) {
                            $socketError = $slow->errCode;
                            break;
                        }
                        $socketError = $slow->getOption(SOL_SOCKET, SO_ERROR);
                    } while ($socketError === 0 && microtime(true) < $deadline);
                    $this->assertContains($socketError, [SOCKET_ECONNRESET, SOCKET_EPIPE], 'The stalled peer must observe disconnection');
                }

                // The regression is retained payload memory, not a particular
                // coroutine count. Allow 8 MiB for runtime/bookkeeping variation;
                // the burst contains roughly 19 MiB of distinct payloads alone.
                $budget = $baseline['memory_used'] + 8 * 1024 * 1024;
                $deadline = microtime(true) + 6;
                do {
                    Coroutine::sleep(0.05);
                    $info = $this->getInfo($http);
                } while ($info['memory_used'] > $budget && microtime(true) < $deadline);
                $this->assertLessThanOrEqual($budget, $info['memory_used'], 'Disconnected clients must release retained payloads');

                $healthy->send('ping');
                $this->assertSame('pong', $healthy->receive());
                if ($replacement instanceof \Utopia\WebSocket\Client) {
                    $replacement->send('ping');
                    $this->assertSame('pong', $replacement->receive());
                }
            } finally {
                $slow->close();
                $healthy->close();
                $replacement?->close();
                $http->close();
            }
        });
    }

    /** @return list<string> */
    private function createMessages(): array
    {
        $messages = [];
        for ($i = 0; $i < 300; $i++) {
            $messages[] = $i . ':' . str_repeat('x', 65536);
        }

        return $messages;
    }

    /** @param list<string> $messages */
    private function sendBatch(Client|Socket $client, array $messages): void
    {
        foreach ($messages as $message) {
            $this->sendMessage($client, 'buffer:' . $message);
        }
        $this->sendMessage($client, 'flush');
    }

    private function sendMessage(Client|Socket $client, string $message): void
    {
        if ($client instanceof Client) {
            $client->send($message);

            return;
        }

        $frame = NativeServer::pack($message, WEBSOCKET_OPCODE_TEXT, SWOOLE_WEBSOCKET_FLAG_FIN | SWOOLE_WEBSOCKET_FLAG_MASK);
        $this->assertSame(\strlen($frame), $client->sendAll($frame));
    }

    private function connectSlowClient(): Socket
    {
        $socket = new Socket(AF_INET, SOCK_STREAM, IPPROTO_IP);
        $this->assertTrue($socket->setOption(SOL_SOCKET, SO_RCVBUF, 1024));
        $this->assertTrue($socket->connect('127.0.0.1', 18081, 2));
        $request = "GET / HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n"
            . "Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n"
            . "Sec-WebSocket-Version: 13\r\n\r\n";
        $this->assertSame(\strlen($request), $socket->sendAll($request));
        $headers = '';
        while (!str_contains($headers, "\r\n\r\n")) {
            $chunk = $socket->recv(4096, 2);
            $this->assertNotFalse($chunk);
            $this->assertNotSame('', $chunk);
            $headers .= $chunk;
        }
        $this->assertStringContainsString('101 Switching Protocols', $headers);

        return $socket;
    }

    private function waitForBatch(HttpClient $http, int $expected): void
    {
        $deadline = microtime(true) + 2;
        do {
            Coroutine::sleep(0.01);
            $info = $this->getInfo($http);
        } while ($info['batches_sent'] < $expected && microtime(true) < $deadline);

        $this->assertSame($expected, $info['batches_sent'], 'The fixture must finish submitting the burst');
    }

    /**
     * @return array{memory_used: int, batches_sent: int}
     */
    private function getInfo(HttpClient $http): array
    {
        $this->assertTrue($http->get('/info'));

        return json_decode($http->body, true, flags: JSON_THROW_ON_ERROR);
    }

    private function testServer(string $host, int $port): void
    {
        run(function () use ($host, $port): void {
            $client = $this->getWebsocket($host, $port);
            $client->connect();

            $client->send('ping');
            $this->assertSame('pong', $client->receive());
            $this->assertEquals(true, $client->isConnected());

            $clientA = $this->getWebsocket($host, $port);
            $clientA->connect();
            $clientB = $this->getWebsocket($host, $port);
            $clientB->connect();

            $clientA->send('ping');
            $this->assertSame('pong', $clientA->receive());
            $clientB->send('pong');
            $this->assertSame('ping', $clientB->receive());

            $clientA->send('broadcast');
            $this->assertSame('broadcast', $client->receive());
            $this->assertSame('broadcast', $clientA->receive());
            $this->assertSame('broadcast', $clientB->receive());

            $clientB->send('broadcast');
            $this->assertSame('broadcast', $client->receive());
            $this->assertSame('broadcast', $clientA->receive());
            $this->assertSame('broadcast', $clientB->receive());

            $clientA->close();
            $clientB->close();

            $client->send('disconnect');
            $this->assertSame('disconnect', $client->receive());

            $client->close();
            $this->assertFalse($client->isConnected());
        });
    }
}
