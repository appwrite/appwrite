<?php

declare(strict_types=1);

namespace Tests\Unit\Platform;

use Appwrite\Platform\Retired;
use Appwrite\Utopia\Request;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Swoole\Http\Request as SwooleRequest;
use Swoole\Http\Response as SwooleResponse;
use Tests\Unit\Execution\CapturingClient;
use Tests\Unit\Execution\FailingClient;
use Utopia\Client\Psr18\ResponseStreamingClientInterface;
use Utopia\Http\Route;
use Utopia\Http\Router;
use Utopia\Psr7\Response as HttpResponse;
use Utopia\Psr7\Stream;

final class RetiredTest extends TestCase
{
    public function testServesRetiredModulesAndSkipsFallbacks(): void
    {
        $users = new SwooleRequest();
        $users->server = ['request_uri' => '/v1/users/u1'];
        $this->assertTrue(Retired::serves(new Request($users)));

        $messaging = new SwooleRequest();
        $messaging->server = ['request_method' => 'POST', 'request_uri' => '/v1/messaging/messages/sms'];
        $this->assertTrue(Retired::serves(new Request($messaging)));

        $storage = new SwooleRequest();
        $storage->server = ['request_uri' => '/v1/storage/buckets/b1/files'];
        $this->assertTrue(Retired::serves(new Request($storage)));

        $locale = new SwooleRequest();
        foreach (['/v1/locale' => true, '/v1/locale/countries/eu' => true, '/v1//locale/countries' => true, '//v1/locale//countries/' => true, '/v1/locales' => false, '/v2/locale' => false, '/locale' => false] as $uri => $retired) {
            $locale->server = ['request_method' => 'GET', 'request_uri' => $uri];
            $this->assertSame($retired, Retired::serves(new Request($locale)), $uri);
        }

        $s3 = new SwooleRequest();
        foreach ([
            '/v1/s3' => true,
            '/v1/s3?X-Amz-Algorithm=AWS4-HMAC-SHA256' => true,
            '/v1/s3/bucket/key.txt' => true,
            '/v1//s3?X-Amz-Algorithm=AWS4-HMAC-SHA256' => true,
            '/v1//s3/bucket/a//b.txt' => true,
            '/v1/s3x' => false,
        ] as $uri => $retired) {
            $s3->server = ['request_method' => 'PUT', 'request_uri' => $uri];
            $this->assertSame($retired, Retired::serves(new Request($s3)), $uri);
        }

        $avatars = new SwooleRequest();
        foreach (['/v1/avatars/initials' => true, '/v1/avatars/teams/t/photo' => true, '/v1//avatars/photo' => true, '/v1/avatarsx' => false] as $uri => $retired) {
            $avatars->server = ['request_method' => 'GET', 'request_uri' => $uri];
            $this->assertSame($retired, Retired::serves(new Request($avatars)), $uri);
        }

        $videos = new SwooleRequest();
        foreach (['/v1/videos' => true, '/v1/videos/v/outputs/hls/master.m3u8' => true, '/v1//videos/codecs' => true, '/v1/videosx' => false, '/v1/project/videos/profiles' => false] as $uri => $retired) {
            $videos->server = ['request_method' => 'GET', 'request_uri' => $uri];
            $this->assertSame($retired, Retired::serves(new Request($videos)), $uri);
        }

        $tokens = new SwooleRequest();
        foreach ([
            ['GET', '/v1/tokens/t', true],
            ['PATCH', '/v1/tokens/t', true],
            ['DELETE', '/v1/tokens/t', true],
            ['GET', '/v1/tokens/buckets/b/files/f', true],
            ['POST', '/v1/tokens/buckets/b/files/f?project=p', true],
            ['GET', '/v1/tokensx/t', false],
            ['POST', '/v1/account/tokens/email', false],
        ] as [$method, $uri, $retired]) {
            $tokens->server = ['request_method' => $method, 'request_uri' => $uri];
            $this->assertSame($retired, Retired::serves(new Request($tokens)), $uri);
        }

        $presences = new SwooleRequest();
        foreach ([
            ['GET', '/v1/presences', true],
            ['HEAD', '/v1/presences/p', true],
            ['PUT', '/v1/presences/p?environment=e', true],
            ['PATCH', '/v1/presences/p', true],
            ['DELETE', '/v1/presences/p', true],
            ['GET', '/v1/presences/usage', true],
            ['GET', '/v1/presencesx/p', false],
        ] as [$method, $uri, $retired]) {
            $presences->server = ['request_method' => $method, 'request_uri' => $uri];
            $this->assertSame($retired, Retired::serves(new Request($presences)), $uri);
        }

        $notifications = new SwooleRequest();
        foreach ([
            ['GET', '/v1/notifications', true],
            ['PATCH', '/v1/notifications', true],
            ['PATCH', '/v1/notifications/n', true],
            ['GET', '/v1/notifications/logos/appwrite?theme=dark', true],
            ['GET', '/v1/notificationsx/n', false],
        ] as [$method, $uri, $retired]) {
            $notifications->server = ['request_method' => $method, 'request_uri' => $uri];
            $this->assertSame($retired, Retired::serves(new Request($notifications)), $uri);
        }

        $teams = new SwooleRequest();
        foreach ([
            '' => ['GET', 'HEAD', 'POST'],
            '/t' => ['GET', 'HEAD', 'PUT', 'DELETE'],
            '/t/prefs' => ['GET', 'HEAD', 'PUT'],
            '/t/memberships' => ['GET', 'HEAD', 'POST'],
            '/t/memberships/m' => ['GET', 'HEAD', 'PATCH', 'DELETE'],
            '/t/memberships/m/status' => ['PATCH'],
            '/t/sso/domains/d/status' => [],
            '/t/installations' => [],
            '/t/installations/i' => [],
            '/t/memberships//status' => [],
            '/t/memberships/m/extra' => [],
            '/t//prefs' => [],
        ] as $path => $methods) {
            foreach (['GET', 'HEAD', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS'] as $method) {
                foreach (['', '/'] as $suffix) {
                    $uri = '/v1/teams' . $path . $suffix;
                    $teams->server = ['request_method' => $method, 'request_uri' => $uri];
                    $this->assertSame(\in_array($method, $methods, true), Retired::serves(new Request($teams)), "$method $uri");
                }
            }
        }

        // A path PHP registers literally stays with PHP, though a retired `:param` route has its shape.
        $table = new \ReflectionProperty(Router::class, 'routes');
        $registered = $table->getValue();
        $placeholders = new \ReflectionProperty(Router::class, 'params');
        $indexes = $placeholders->getValue();
        try {
            Router::addRoute(new Route('GET', '/v1/account/sessions/literal'));
            $param = new Route('GET', '/v1/account/sessions/:id');
            Router::addRoute($param);
            Router::addRouteAlias('/v1/account/sessions/aliased', $param);
            $session = new SwooleRequest();
            foreach (['GET', 'HEAD'] as $method) {
                foreach (['literal' => false, 'literal/' => false, 'aliased' => false, 'other' => true, 'current' => true] as $id => $retired) {
                    $session->server = ['request_method' => $method, 'request_uri' => "/v1/account/sessions/$id"];
                    $this->assertSame($retired, Retired::serves(new Request($session)), "$method $id");
                }
            }
        } finally {
            $table->setValue(null, $registered);
            $placeholders->setValue(null, $indexes);
        }

        $fallback = new SwooleRequest();
        $fallback->server = ['request_uri' => '/v1/storage/buckets/b1/files'];
        $fallback->header = ['x-appwrite-fallback' => '1'];
        $this->assertFalse(Retired::serves(new Request($fallback)));

        $other = new SwooleRequest();
        $other->server = ['request_uri' => '/v1/databases'];
        $this->assertFalse(Retired::serves(new Request($other)));
    }

    public function testEndpointUsesStorageOverrideWhenSet(): void
    {
        $prevGraphql = \getenv('_APP_RUST_GRAPHQL_ENDPOINT');
        $prevStorage = \getenv('_APP_RUST_STORAGE_ENDPOINT');

        try {
            \putenv('_APP_RUST_GRAPHQL_ENDPOINT=http://appwrite-rust');
            \putenv('_APP_RUST_STORAGE_ENDPOINT=');

            $storage = new SwooleRequest();
            $storage->server = ['request_uri' => '/v1/storage/buckets'];
            $s3Root = new SwooleRequest();
            $s3Root->server = ['request_uri' => '/v1/s3'];
            $s3Presigned = new SwooleRequest();
            $s3Presigned->server = ['request_uri' => '/v1/s3?X-Amz-Algorithm=AWS4-HMAC-SHA256'];
            $s3Object = new SwooleRequest();
            $s3Object->server = ['request_uri' => '/v1/s3/bucket/object.txt'];
            $avatars = new SwooleRequest();
            $avatars->server = ['request_uri' => '/v1/avatars/photo'];
            $users = new SwooleRequest();
            $users->server = ['request_uri' => '/v1/users'];
            $videos = new SwooleRequest();
            $videos->server = ['request_uri' => '/v1/videos'];
            $tokens = new SwooleRequest();
            $tokens->server = ['request_uri' => '/v1/tokens/buckets/b/files/f?environment=e'];

            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($storage)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($s3Root)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($s3Presigned)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($s3Object)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($avatars)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($users)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($videos)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($tokens)));

            \putenv('_APP_RUST_STORAGE_ENDPOINT=http://appwrite-rust-storage');
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($storage)));
            $emptySegment = new SwooleRequest();
            $emptySegment->server = ['request_uri' => '/v1//storage/buckets'];
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($emptySegment)));
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($s3Root)));
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($s3Presigned)));
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($s3Object)));
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($avatars)));
            $this->assertSame('http://appwrite-rust', Retired::endpoint(new Request($users)));
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($videos)));
            $this->assertSame('http://appwrite-rust-storage', Retired::endpoint(new Request($tokens)));
        } finally {
            \putenv($prevGraphql === false ? '_APP_RUST_GRAPHQL_ENDPOINT' : "_APP_RUST_GRAPHQL_ENDPOINT={$prevGraphql}");
            \putenv($prevStorage === false ? '_APP_RUST_STORAGE_ENDPOINT' : "_APP_RUST_STORAGE_ENDPOINT={$prevStorage}");
        }
    }

    public function testForwardsMembershipCookiesSeparately(): void
    {
        $incoming = new SwooleRequest();
        $incoming->server = ['request_method' => 'PATCH', 'request_uri' => '/v1/teams/t/memberships/m/status'];
        $cookies = [
            'session=first; Path=/; Expires=Wed, 21 Oct 2037 07:28:00 GMT; HttpOnly',
            'session_legacy=second; Path=/; Secure; SameSite=None',
        ];
        $client = new CapturingClient([(new HttpResponse(200))->withHeader('Set-Cookie', $cookies)]);
        $log = [];
        $response = $this->recordingResponse($log);

        $status = (new Retired('http://rust.test', $client))->forward(new Request($incoming), $response);

        $this->assertSame(200, $status);
        $this->assertSame($cookies, $log['headers']['set-cookie']);
    }

    public function testForwardsRepeatedHeadersSeparately(): void
    {
        $incoming = new SwooleRequest();
        $incoming->server = ['request_method' => 'GET', 'request_uri' => '/v1/avatars/flags/us'];
        $directives = ['no-cache, no-store, must-revalidate', 'private, max-age=2592000'];
        $client = new CapturingClient([
            (new HttpResponse(200))->withHeader('Cache-Control', $directives)->withHeader('Content-Type', 'image/png'),
        ]);
        $log = [];
        $response = $this->recordingResponse($log);

        $status = (new Retired('http://rust.test', $client))->forward(new Request($incoming), $response);

        $this->assertSame(200, $status);
        $this->assertSame($directives, $log['headers']['cache-control']);
        $this->assertSame('image/png', $log['headers']['content-type']);
    }

    public function testReconstructsMultipartUploadsAndChunksLargeResponses(): void
    {
        $tmpFile = \tempnam(\sys_get_temp_dir(), 'retired-upload-');
        $this->assertIsString($tmpFile);
        \file_put_contents($tmpFile, 'file-contents');

        try {
            $incoming = new SwooleRequest();
            $incoming->server = ['request_method' => 'POST', 'request_uri' => '/v1/storage/buckets/b1/files'];
            $incoming->header = ['content-type' => 'multipart/form-data; boundary=orig', 'x-appwrite-project' => 'p1'];
            $incoming->post = ['fileId' => 'f1', 'permissions' => ['read("any")']];
            $incoming->files = [
                'file' => [
                    'name' => 'demo.txt',
                    'type' => 'text/plain',
                    'tmp_name' => $tmpFile,
                    'error' => 0,
                    'size' => 13,
                ],
            ];

            $bigReply = \str_repeat('B', 2_200_000);
            $client = new CapturingClient([
                (new HttpResponse(201))
                    ->withHeader('Content-Type', 'application/octet-stream')
                    ->withBody(new Stream($bigReply)),
            ]);
            $log = [];
            $swoole = $this->recordingResponse($log);

            $status = (new Retired('http://rust.test', $client))->forward(new Request($incoming), $swoole);

            $this->assertSame(201, $status);
            $sent = $client->requests[0];
            $this->assertStringStartsWith('multipart/form-data; boundary=----AppwriteRetiredForward', $sent->getHeaderLine('content-type'));
            $sentBody = (string)$sent->getBody();
            $this->assertStringContainsString('name="fileId"' . "\r\n\r\n" . 'f1', $sentBody);
            $this->assertStringContainsString('name="permissions[0]"' . "\r\n\r\n" . 'read("any")', $sentBody);
            $this->assertStringContainsString('name="file"; filename="demo.txt"', $sentBody);
            $this->assertStringContainsString("Content-Type: text/plain\r\n\r\nfile-contents", $sentBody);
            $this->assertCount(3, $log['writes']);
            $this->assertSame($bigReply, \implode('', $log['writes']) . $log['ended']);
        } finally {
            @\unlink($tmpFile);
        }
    }

    public function testStreamsLargeResponsesIncrementallyAndUsesEndForSmallBodies(): void
    {
        $incoming = new SwooleRequest();
        $incoming->server = ['request_method' => 'GET', 'request_uri' => '/v1/storage/buckets/b1/files/f1/download'];

        // Small body (<= 1 MiB) finishes via end($body) so Swoole computes Content-Length.
        $smallLog = [];
        $smallSwoole = $this->recordingResponse($smallLog);
        $smallClient = new class () implements ClientInterface, ResponseStreamingClientInterface {
            public function supportsResponseStreaming(): bool
            {
                return true;
            }

            public function sendRequest(RequestInterface $request): ResponseInterface
            {
                throw new \LogicException('Expected streaming transfer.');
            }

            public function stream(RequestInterface $request, callable $sink, ?callable $onResponse = null): ResponseInterface
            {
                $meta = (new HttpResponse(206))->withHeader('Content-Range', 'bytes 0-0/10');
                if ($onResponse !== null) {
                    $onResponse($meta);
                }
                $sink('x');

                return $meta;
            }
        };

        $this->assertSame(206, (new Retired('http://rust.test', $smallClient))->forward(new Request($incoming), $smallSwoole));
        $this->assertSame([], $smallLog['writes']);
        $this->assertSame('x', $smallLog['ended']);

        // Large body (> 1 MiB) streams incrementally once the buffer crosses the threshold.
        $largeLog = [];
        $largeSwoole = $this->recordingResponse($largeLog);
        $largeClient = new class () implements ClientInterface, ResponseStreamingClientInterface {
            public function supportsResponseStreaming(): bool
            {
                return true;
            }

            public function sendRequest(RequestInterface $request): ResponseInterface
            {
                throw new \LogicException('Expected streaming transfer.');
            }

            public function stream(RequestInterface $request, callable $sink, ?callable $onResponse = null): ResponseInterface
            {
                $meta = (new HttpResponse(200))->withHeader('Content-Type', 'application/octet-stream');
                if ($onResponse !== null) {
                    $onResponse($meta);
                }
                $sink(\str_repeat('A', 700_000));
                $sink(\str_repeat('B', 700_000));
                $sink(\str_repeat('C', 200_000));

                return $meta;
            }
        };

        $this->assertSame(200, (new Retired('http://rust.test', $largeClient))->forward(new Request($incoming), $largeSwoole));
        $this->assertCount(3, $largeLog['writes']);
        $this->assertSame('', $largeLog['ended']);
        $this->assertSame(1_600_000, \strlen(\implode('', $largeLog['writes'])));
    }

    public function testReturns502WhenRustApiCannotBeReached(): void
    {
        $incoming = new SwooleRequest();
        $incoming->server = ['request_method' => 'GET', 'request_uri' => '/v1/storage/buckets'];
        $log = [];
        $swoole = $this->recordingResponse($log);

        $status = (new Retired('http://rust.test', new FailingClient()))->forward(new Request($incoming), $swoole);

        $this->assertSame(502, $status);
        $this->assertSame(502, $log['statusCode']);
        $decoded = \json_decode($log['ended'] ?? '', true);
        $this->assertSame('general_server_error', $decoded['type'] ?? null);
    }

    public function testPreservesHeadContentLengthAndAvoidsDuplicateQuery(): void
    {
        $head = new SwooleRequest();
        $head->server = [
            'request_method' => 'HEAD',
            'request_uri' => '/v1/s3/bucket/object.txt',
        ];
        $headClient = new CapturingClient([
            (new HttpResponse(200))->withHeader('Content-Length', '439'),
        ]);
        $headLog = [];
        $headSwoole = $this->recordingResponse($headLog);

        $this->assertSame(200, (new Retired('http://rust.test', $headClient))->forward(new Request($head), $headSwoole));
        $this->assertSame('439', $headLog['headers']['content-length'] ?? null);

        $presigned = new SwooleRequest();
        $presigned->server = [
            'request_method' => 'GET',
            'request_uri' => '/v1/s3?X-Amz-Algorithm=AWS4-HMAC-SHA256',
            'query_string' => 'X-Amz-Algorithm=AWS4-HMAC-SHA256',
        ];
        $queryClient = new CapturingClient([new HttpResponse(200)]);
        $queryLog = [];
        $querySwoole = $this->recordingResponse($queryLog);

        $this->assertSame(200, (new Retired('http://rust.test', $queryClient))->forward(new Request($presigned), $querySwoole));
        $this->assertSame('http://rust.test/v1/s3?X-Amz-Algorithm=AWS4-HMAC-SHA256', (string) $queryClient->requests[0]->getUri());
    }

    /**
     * @param array<string, mixed> $log
     */
    private function recordingResponse(array &$log): SwooleResponse
    {
        $log = [
            'statusCode' => 0,
            'headers' => [],
            'writes' => [],
            'ended' => null,
            'events' => [],
        ];

        return new class ($log) extends SwooleResponse {
            /** @param array<string, mixed> $log */
            public function __construct(private array &$log)
            {
            }

            public function status(int $http_code, string $reason = ''): bool
            {
                $this->log['statusCode'] = $http_code;
                $this->log['events'][] = "status:{$http_code}";
                return true;
            }

            public function header(string $key, array|string|\Stringable $value, bool $format = true): bool
            {
                $this->log['headers'][\strtolower($key)] = $value;
                foreach ((array) $value as $line) {
                    $this->log['events'][] = 'header:' . \strtolower($key) . '=' . $line;
                }
                return true;
            }

            public function write(string $content): bool
            {
                $this->log['writes'][] = $content;
                $this->log['events'][] = "write:{$content}";
                return true;
            }

            public function end(?string $content = null): bool
            {
                $this->log['ended'] = $content ?? '';
                $this->log['events'][] = 'end:' . ($content ?? '');
                return true;
            }

            public function close(): bool
            {
                $this->log['events'][] = 'close';
                return true;
            }
        };
    }
}
