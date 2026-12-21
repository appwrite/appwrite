<?php

declare(strict_types=1);

namespace Utopia\Client\Tests\Adapter\Curl;

use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Client\Adapter;
use Utopia\Client\Adapter\Curl\Client;
use Utopia\Client\Destinations\IPRange;
use Utopia\Client\Destinations\PublicInternet;
use Utopia\Client\Exception\DestinationException;
use Utopia\Client\Exception\NetworkException;
use Utopia\Client\Exception\TimeoutException;
use Utopia\Client\Tests\Adapter\AdapterContract;
use Utopia\Client\Tests\Server\Http;
use Utopia\Psr7\ContentType;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request;
use Utopia\Psr7\Request\Multipart\Part;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

final class ClientTest extends AdapterContract
{
    public function testResponseHeadersArriveBeforeStreamedBody(): void
    {
        Http::raw("HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 2-5/8\r\nConnection: close\r\n\r\ncdef", function (int $port): void {
            $headers = null;
            $body = '';
            $client = new \Utopia\Client\Decorator\Retry(new \Utopia\Client\Client(new Client()));
            $response = $client->stream(
                new Request(Method::GET, \Utopia\Psr7\Uri::parse('http://127.0.0.1:' . $port)),
                function (string $chunk) use (&$headers, &$body): void {
                    $this->assertSame('bytes 2-5/8', $headers);
                    $body .= $chunk;
                },
                function (ResponseInterface $response) use (&$headers): void {
                    $this->assertSame(206, $response->getStatusCode());
                    $headers = $response->getHeaderLine('Content-Range');
                }
            );
            $this->assertSame('cdef', $body);
            $this->assertSame('', (string) $response->getBody());
        });
    }

    public function testResponseNotificationOnlySeesTheFinalRedirectHop(): void
    {
        Http::serve(function (int $port): void {
            $statuses = [];
            $body = '';
            new Client()->withFollowRedirects()->stream(
                new Request(Method::GET, \Utopia\Psr7\Uri::parse('http://127.0.0.1:' . $port . '/redirect')),
                function (string $chunk) use (&$body, &$statuses): void {
                    $this->assertSame([200], $statuses);
                    $body .= $chunk;
                },
                static function (ResponseInterface $response) use (&$statuses): void {
                    $statuses[] = $response->getStatusCode();
                }
            );
            $this->assertSame([200], $statuses);
            $this->assertSame('final', $body);
        });
    }

    public function testEmptyResponseStillNotifiesHeaders(): void
    {
        Http::raw("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n", function (int $port): void {
            $statuses = [];
            $body = '';
            new Client()->stream(
                new Request(Method::GET, \Utopia\Psr7\Uri::parse('http://127.0.0.1:' . $port)),
                static function (string $chunk) use (&$body): void {
                    $body .= $chunk;
                },
                static function (ResponseInterface $response) use (&$statuses): void {
                    $statuses[] = $response->getStatusCode();
                }
            );
            $this->assertSame([204], $statuses);
            $this->assertSame('', $body);
        });
    }

    public function testItStreamsLargeRequestBodiesWithBoundedMemory(): void
    {
        $size = 8 * 1024 * 1024;
        $path = $this->writeLargeTempFile($size);

        try {
            Http::serve(function (int $port) use ($path, $size): void {
                $expected = $size . ':' . hash_file('sha256', $path);
                $request = new Request\Factory()
                    ->createRequest(Method::POST, 'http://127.0.0.1:' . $port . '/body-info')
                    ->withBody(new Stream\Factory()->createStreamFromFile($path));

                $peak = $this->peakWhileSending($request);

                $this->assertSame($expected, $peak['body']);
                $this->assertLessThan(2 * 1_048_576, $peak['peak'], 'Uploading must not buffer the whole body.');
            });
        } finally {
            unlink($path);
        }
    }

    public function testItStreamsLargeTemporaryBodiesWithBoundedMemory(): void
    {
        $size = 8 * 1024 * 1024;
        $body = new Stream\Factory()->createStream(str_repeat('a', $size));

        Http::serve(function (int $port) use ($body, $size): void {
            $request = new Request\Factory()
                ->createRequest(Method::POST, 'http://127.0.0.1:' . $port . '/body-info')
                ->withBody($body);

            $peak = $this->peakWhileSending($request);

            $this->assertSame($size . ':' . hash('sha256', str_repeat('a', $size)), $peak['body']);
            $this->assertLessThan(2 * 1_048_576, $peak['peak'], 'A temporary body that spilled to disk must not be read back into memory.');
        });
    }

    public function testItDoesNotWaitForContinueOnLargeBodies(): void
    {
        Http::serve(function (int $port): void {
            $request = new Request\Factory()
                ->createRequest(Method::POST, 'http://127.0.0.1:' . $port . '/expect')
                ->withBody(new Stream\Factory()->createStream(str_repeat('a', 2 * 1024 * 1024)));

            $response = $this->createAdapter()->sendRequest($request);

            $this->assertSame('', (string) $response->getBody());
        });
    }

    public function testItStreamsLargeMultipartUploadsWithBoundedMemory(): void
    {
        $size = 8 * 1024 * 1024;
        $path = $this->writeLargeTempFile($size);

        try {
            Http::serve(function (int $port) use ($path, $size): void {
                $request = new Request\Factory()->multipart(Method::POST, 'http://127.0.0.1:' . $port . '/multipart', [
                    'name' => 'Ada',
                    'file' => Part::file('file', $path, 'data.bin', ContentType::OCTET_STREAM),
                ]);

                $peak = $this->peakWhileSending($request);

                $this->assertSame('Ada:' . $size . ':' . hash_file('sha256', $path), $peak['body']);
                $this->assertLessThan(2 * 1_048_576, $peak['peak'], 'Multipart uploads must not buffer the whole file.');
            });
        } finally {
            unlink($path);
        }
    }

    /**
     * @return array{body: string, peak: int}
     */
    private function peakWhileSending(RequestInterface $request): array
    {
        $baseline = memory_get_usage();
        memory_reset_peak_usage();

        $response = $this->createAdapter()->sendRequest($request);

        return [
            'body' => (string) $response->getBody(),
            'peak' => memory_get_peak_usage() - $baseline,
        ];
    }

    public function testTheMaximumFileSizeCapsTheDecodedBody(): void
    {
        Http::serve(function (int $port): void {
            // 280 KB of text compresses to well under the 10 KB cap, so cURL's own wire check passes.
            $client = new Client(options: [\CURLOPT_MAXFILESIZE_LARGE => 10_000]);
            $request = new \Utopia\Psr7\Request\Factory()->createRequest(Method::GET, 'http://127.0.0.1:' . $port . '/gzip?repeat=40000');

            try {
                $client->sendRequest($request);
                $this->fail('A decoded body past the maximum file size was accepted.');
            } catch (NetworkException $networkException) {
                $this->assertSame(\CURLE_FILESIZE_EXCEEDED, $networkException->getCode());
            }

            $small = new \Utopia\Psr7\Request\Factory()->createRequest(Method::GET, 'http://127.0.0.1:' . $port . '/gzip?repeat=64');
            $this->assertSame(64 * 7, \strlen((string) $client->sendRequest($small)->getBody()));
        });
    }

    /**
     * @return array<string, array{array<int, mixed>}>
     */
    public static function bodyOptions(): array
    {
        return [
            'write callback' => [[\CURLOPT_WRITEFUNCTION => static fn (\CurlHandle $handle, string $chunk): int => \strlen($chunk)]],
            'return transfer' => [[\CURLOPT_RETURNTRANSFER => true]],
            'file' => [[\CURLOPT_FILE => \fopen('php://memory', 'w+')]],
        ];
    }

    /**
     * @param array<int, mixed> $options
     */
    #[\PHPUnit\Framework\Attributes\DataProvider('bodyOptions')]
    public function testTheAdapterKeepsTheResponseBodyAndItsCapOverCallerOptions(array $options): void
    {
        Http::serve(function (int $port) use ($options): void {
            $client = new Client(options: $options + [\CURLOPT_MAXFILESIZE_LARGE => 10_000]);
            $factory = new Request\Factory();

            \ob_start();
            try {
                $response = $client->sendRequest($factory->createRequest(Method::GET, 'http://127.0.0.1:' . $port . '/gzip?repeat=64'));
            } finally {
                $printed = (string) \ob_get_clean();
            }

            $this->assertSame('', $printed);
            $this->assertSame(64 * 7, \strlen((string) $response->getBody()));

            try {
                $client->sendRequest($factory->createRequest(Method::GET, 'http://127.0.0.1:' . $port . '/gzip?repeat=40000'));
                $this->fail('A decoded body past the maximum file size was accepted.');
            } catch (NetworkException $networkException) {
                $this->assertSame(\CURLE_FILESIZE_EXCEEDED, $networkException->getCode());
            }
        });
    }

    public function testAnEnvironmentProxyCannotCarryARequestPastTheDestination(): void
    {
        // An allowed proxy in front of a disallowed target: checking the proxy's address alone would pass
        $proxy = \stream_socket_server('tcp://127.0.0.1:0');
        $target = \stream_socket_server('tcp://127.0.0.2:0');
        $this->assertNotFalse($proxy);
        $this->assertNotFalse($target);

        $client = $this->createAdapter(destinations: new PublicInternet(new IPRange('127.0.0.1')));
        $request = new Request\Factory()->createRequest(Method::GET, 'http://' . \stream_socket_get_name($target, false) . '/');

        \putenv('http_proxy=http://' . \stream_socket_get_name($proxy, false));
        try {
            $client->sendRequest($request);
            $this->fail('The request left through the proxy.');
        } catch (DestinationException) {
            // refused on the direct connection to 127.0.0.2
        } finally {
            \putenv('http_proxy');
        }

        foreach ([$proxy, $target] as $server) {
            $connection = @\stream_socket_accept($server, 0.2);
            $received = '';
            if ($connection !== false) {
                \stream_set_blocking($connection, false);
                $received = (string) \fread($connection, 1024);
            }

            $this->assertSame('', $received);
        }
    }

    public function testARefusedHostIsNeverConnectedTo(): void
    {
        // A listening port and a closed one must fail the same way, without a connection
        $open = \stream_socket_server('tcp://127.0.0.2:0');
        $this->assertNotFalse($open);
        $closed = \stream_socket_server('tcp://127.0.0.2:0');
        $this->assertNotFalse($closed);
        $closedAddress = (string) \stream_socket_get_name($closed, false);
        \fclose($closed);

        $client = $this->createAdapter(destinations: new PublicInternet());
        $factory = new Request\Factory();

        $errors = [];
        foreach ([(string) \stream_socket_get_name($open, false), $closedAddress] as $address) {
            try {
                $client->sendRequest($factory->createRequest(Method::GET, 'http://' . $address . '/'));
                $this->fail('The request reached ' . $address);
            } catch (DestinationException $destinationException) {
                $errors[] = [$destinationException->getCode(), $destinationException->getMessage()];
            }
        }

        $this->assertSame([
            [\CURLE_ABORTED_BY_CALLBACK, 'Connection to 127.0.0.2 refused: not an allowed destination.'],
            [\CURLE_ABORTED_BY_CALLBACK, 'Connection to 127.0.0.2 refused: not an allowed destination.'],
        ], $errors);
        $this->assertFalse(@\stream_socket_accept($open, 0.2), 'The refused host was connected to.');
    }

    public function testAHostnameIsResolvedAndCheckedBeforeConnecting(): void
    {
        $server = \stream_socket_server('tcp://127.0.0.1:0');
        $this->assertNotFalse($server);
        $port = (int) \substr((string) \stream_socket_get_name($server, false), \strlen('127.0.0.1:'));
        $request = new Request\Factory()->createRequest(Method::GET, 'http://localhost:' . $port . '/');

        try {
            $this->createAdapter(destinations: new PublicInternet())->sendRequest($request);
            $this->fail('The request reached localhost.');
        } catch (DestinationException $destinationException) {
            $this->assertSame(\CURLE_ABORTED_BY_CALLBACK, $destinationException->getCode());
            $this->assertContains($destinationException->getMessage(), [
                'Connection to 127.0.0.1 refused: not an allowed destination.',
                'Connection to ::1 refused: not an allowed destination.',
            ]);
        }

        $this->assertFalse(@\stream_socket_accept($server, 0.2), 'The refused hostname was connected to.');
        \fclose($server);
    }

    public function testAHostnameIsPinnedToItsAllowedAddresses(): void
    {
        Http::serve(function (int $port): void {
            // localhost may also resolve to ::1, which this destination refuses
            $client = $this->createAdapter(destinations: new PublicInternet(new IPRange('127.0.0.1')));
            $request = new Request\Factory()->createRequest(Method::GET, 'http://localhost:' . $port . '/hops/0');

            $response = $client->sendRequest($request);

            $this->assertSame(200, $response->getStatusCode());
            $this->assertSame('hopped', (string) $response->getBody());
        });
    }

    public function testARefusedRedirectTargetIsNeverConnectedTo(): void
    {
        $target = \stream_socket_server('tcp://127.0.0.2:0');
        $this->assertNotFalse($target);
        $targetUrl = 'http://' . \stream_socket_get_name($target, false) . '/final';

        Http::serve(function (int $port) use ($target, $targetUrl): void {
            $client = $this->createAdapter(destinations: new PublicInternet(new IPRange('127.0.0.1')))->withFollowRedirects();
            $factory = new Request\Factory();

            // Allowed hops are still followed, and only the final body reaches the caller
            $response = $client->sendRequest($factory->createRequest(Method::GET, 'http://127.0.0.1:' . $port . '/hops/3'));
            $this->assertSame(200, $response->getStatusCode());
            $this->assertSame('hopped', (string) $response->getBody());

            try {
                $client->sendRequest($factory->createRequest(Method::GET, 'http://127.0.0.1:' . $port . '/redirect-to?to=' . \urlencode($targetUrl)));
                $this->fail('A redirect reached an address the destination does not allow.');
            } catch (DestinationException $destinationException) {
                $this->assertSame(\CURLE_ABORTED_BY_CALLBACK, $destinationException->getCode());
                $this->assertSame('Connection to 127.0.0.2 refused: not an allowed destination.', $destinationException->getMessage());
            }

            $this->assertFalse(@\stream_socket_accept($target, 0.2), 'The refused redirect target was connected to.');
        });
    }

    /**
     * @param array<int, mixed> $transportOptions
     */
    protected function newAdapter(array $transportOptions = []): Adapter
    {
        return new Client(new Response\Factory(), new Stream\Factory(), $transportOptions);
    }

    protected function runAdapter(callable $callback): void
    {
        $callback();
    }

    protected function requireAdapterAvailable(): void
    {
        $this->assertTrue(\extension_loaded('curl'), 'The curl extension is required.');
    }

    public function testTheTotalTimeoutCoversEveryRedirectHop(): void
    {
        Http::serve(function (int $port): void {
            // Five responses of 0.4 seconds each: every hop fits in the timeout, the chain does not.
            $client = $this->createAdapter(destinations: new PublicInternet(new IPRange('127.0.0.1')))->withFollowRedirects()->withTimeout(1.0);
            $started = \microtime(true);

            try {
                $client->sendRequest(new Request\Factory()->createRequest(Method::GET, 'http://127.0.0.1:' . $port . '/slow-hops/4'));
                $this->fail('The redirect chain outlasted the total timeout.');
            } catch (TimeoutException $timeoutException) {
                $this->assertSame(\CURLE_OPERATION_TIMEDOUT, $timeoutException->getCode());
            }

            $this->assertLessThan(1.6, \microtime(true) - $started);
        });
    }

    /**
     * @return array<int, mixed>
     */
    protected function invalidTransportOptions(): array
    {
        return [
            999_999_999 => true,
        ];
    }

    /**
     * @return array<int, int>
     */
    protected function timeoutOptions(float $timeout, ?float $connectTimeout = null): array
    {
        $options = [
            \CURLOPT_TIMEOUT_MS => (int) round($timeout * 1000),
        ];

        if ($connectTimeout !== null) {
            $options[\CURLOPT_CONNECTTIMEOUT_MS] = (int) round($connectTimeout * 1000);
        }

        return $options;
    }

    /**
     * @return array<int, mixed>
     */
    protected function proxyOptions(int $port): array
    {
        return [
            \CURLOPT_PROXY => '127.0.0.1:' . $port,
            \CURLOPT_PROXYTYPE => \CURLPROXY_SOCKS5,
        ];
    }

    /**
     * @return array<int, bool>
     */
    protected function followRedirectsTransportOptions(bool $enabled): array
    {
        return [
            \CURLOPT_FOLLOWLOCATION => $enabled,
        ];
    }
}
