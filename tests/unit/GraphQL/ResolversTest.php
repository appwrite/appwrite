<?php

declare(strict_types=1);

namespace Tests\Unit\GraphQL;

use Appwrite\GraphQL\Exception as GQLException;
use Appwrite\GraphQL\Resolvers;
use Appwrite\GraphQL\RustResolver;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Swoole\Coroutine;
use Swoole\Coroutine\Http\Server as RustServer;
use Swoole\Http\Request as SwooleRequest;
use Swoole\Http\Response as SwooleResponse;
use Swoole\Runtime;
use Tests\Unit\Execution\CapturingClient;
use Tests\Unit\Execution\FailingClient;
use Utopia\Client\Psr18\ResponseStreamingClientInterface;
use Utopia\Database\Validator\Authorization;
use Utopia\DI\Container;
use Utopia\Http\Http;
use Utopia\Http\Route;
use Utopia\Psr7\Response as HttpResponse;
use Utopia\Psr7\Stream;

use function Swoole\Coroutine\run;

final class ResolversTest extends TestCase
{
    private const float FIELD_SECONDS = 0.05;

    public function testRustFieldForwardsRequestContextAndOnlyQueryArguments(): void
    {
        $incoming = new SwooleRequest();
        $incoming->server = ['remote_addr' => '192.0.2.2'];
        $incoming->get = ['project' => 'example', 'mode' => 'admin', 'query' => '{ usersList { total } }'];
        $incoming->cookie = ['session' => 'example'];
        $incoming->header = [
            'host' => 'api.example.com',
            'x-appwrite-key' => 'example',
            'x-appwrite-response-format' => '1.6.0',
            'x-forwarded-for' => '192.0.2.1',
            'connection' => 'keep-alive, X-Hop',
            'x-hop' => 'remove',
            'x-appwrite-fallback' => '1',
            'content-type' => 'application/json',
            'content-length' => '45',
            'accept-encoding' => 'gzip',
        ];
        $client = new CapturingClient([new HttpResponse(body: new Stream('{"prefs":{},"targets":[]}'))]);
        $resolver = new RustResolver('http://rust.test/', $client);

        $result = $resolver->resolve((new Request($incoming))->setPayload([]), 'GET', '/v1/users/:userId/targets/:targetId', [
            'userId' => 'a/b',
            'targetId' => 'x ?',
            'queries' => ['a+b', 'second'],
            'search' => null,
            'total' => false,
        ]);

        $sent = $client->requests[0];
        $this->assertSame('GET', $sent->getMethod());
        $this->assertSame('/v1/users/a%2Fb/targets/x%20%3F', $sent->getUri()->getPath());
        \parse_str($sent->getUri()->getQuery(), $query);
        \ksort($query);
        $this->assertSame([
            'mode' => 'admin',
            'project' => 'example',
            'queries' => ['a+b', 'second'],
            'total' => '0',
        ], $query);
        $this->assertSame('api.example.com', $sent->getHeaderLine('host'));
        $this->assertSame('example', $sent->getHeaderLine('x-appwrite-key'));
        $this->assertSame('1.6.0', $sent->getHeaderLine('x-appwrite-response-format'));
        $this->assertSame('session=example', $sent->getHeaderLine('cookie'));
        $this->assertSame('192.0.2.1, 192.0.2.2', $sent->getHeaderLine('x-forwarded-for'));
        $this->assertSame('graphql', $sent->getHeaderLine('x-appwrite-source'));
        foreach (['connection', 'x-hop', 'content-length', 'content-type', 'accept-encoding', 'x-appwrite-fallback'] as $name) {
            $this->assertFalse($sent->hasHeader($name), $name);
        }
        $this->assertSame('{"prefs":{},"targets":[]}', \json_encode($result));

        // Accepting an invitation as a guest creates the session on the outer response.
        $cookies = ['session=demo; Path=/; HttpOnly; SameSite=Lax', 'legacy=demo; Path=/; HttpOnly'];
        $accepted = (new HttpResponse(body: new Stream('{"confirm":true}')))
            ->withHeader('Set-Cookie', $cookies)
            ->withHeader('X-Fallback-Cookies', 'fallback')
            ->withHeader('X-Other', 'ignore');
        $outer = new Response(new SwooleResponse());
        $resolver = new RustResolver('http://rust.test/', new CapturingClient([$accepted]));
        $resolver->resolve(
            (new Request($incoming))->setPayload([]),
            'PATCH',
            '/v1/teams/:teamId/memberships/:membershipId/status',
            ['teamId' => 't', 'membershipId' => 'm'],
            outer: $outer,
        );
        $this->assertSame($cookies, $outer->getHeaders()['set-cookie']);
        $this->assertSame(['fallback'], $outer->getHeaders()['x-fallback-cookies']);
        $this->assertArrayNotHasKey('x-other', $outer->getHeaders());
    }

    public static function impersonationParameters(): iterable
    {
        foreach (['impersonateuserid', 'impersonateUserId'] as $name) {
            yield $name => [$name, 'user1'];
        }
        foreach (['impersonateemail', 'impersonateEmail'] as $name) {
            yield $name => [$name, 'user+test@example.com'];
        }
        foreach (['impersonatephone', 'impersonatePhone'] as $name) {
            yield $name => [$name, '+12025550123'];
        }
    }

    #[DataProvider('impersonationParameters')]
    public function testRustFieldOnlyInheritsContextFromOuterQuery(string $name, string $value): void
    {
        $context = ['project' => 'example', 'environment' => 'preview', $name => $value];
        $incoming = new SwooleRequest();
        $incoming->get = $context + ['search' => 'outer', 'queries' => ['outer'], 'total' => '0'];
        $client = new CapturingClient([new HttpResponse(body: new Stream('{}'))]);
        $resolver = new RustResolver('http://rust.test', $client);

        $resolver->resolve(new Request($incoming), 'GET', '/v1/users', ['search' => 'field']);

        \parse_str($client->requests[0]->getUri()->getQuery(), $query);
        $expected = ['search' => 'field'] + $context;
        \ksort($expected);
        \ksort($query);
        $this->assertSame($expected, $query);
    }

    public static function rustErrors(): iterable
    {
        foreach ([400, 401, 403, 404, 429] as $status) {
            yield (string)$status => [$status, \json_encode(['code' => $status, 'message' => 'API error']), $status, 'API error'];
        }
        yield 'invalid JSON' => [200, '<html>', 500, 'Failed to resolve GraphQL field.'];
        yield 'missing message' => [404, '{}', 500, 'Failed to resolve GraphQL field.'];
        yield 'unavailable' => [null, '', 500, 'Failed to resolve GraphQL field.'];
    }

    #[DataProvider('rustErrors')]
    public function testRustFieldErrors(?int $status, string $body, int $code, string $message): void
    {
        $client = $status === null ? new FailingClient() : new CapturingClient([new HttpResponse($status, body: new Stream($body))]);
        $this->expectException(GQLException::class);
        $this->expectExceptionCode($code);
        $this->expectExceptionMessage($message);

        (new RustResolver('http://rust.test', $client))->resolve(new Request(new SwooleRequest()), 'GET', '/v1/users', []);
    }

    public function testRustFieldEncodesMultipartFileUploads(): void
    {
        $tmpFile = \tempnam(\sys_get_temp_dir(), 'gql-rust-upload-');
        $this->assertIsString($tmpFile);
        \file_put_contents($tmpFile, 'hello-png-bytes');

        try {
            $incoming = new SwooleRequest();
            $incoming->get = ['project' => 'example'];
            $incoming->header = [
                'host' => 'api.example.com',
                'content-type' => 'multipart/form-data; boundary=outer',
                'x-appwrite-project' => 'example',
            ];
            $client = new CapturingClient([new HttpResponse(201, body: new Stream('{"$id":"file-1","name":"logo.png"}'))]);
            $resolver = new RustResolver('http://rust.test', $client);

            $result = $resolver->resolve(
                new Request($incoming),
                'POST',
                '/v1/storage/buckets/:bucketId/files',
                [
                    'bucketId' => 'bucket-1',
                    'fileId' => 'file-1',
                    'file' => [
                        'name' => 'logo.png',
                        'type' => 'image/png',
                        'tmp_name' => $tmpFile,
                        'error' => 0,
                        'size' => 15,
                    ],
                    'permissions' => ['read("any")'],
                    'folder' => null,
                ],
                multipart: true,
            );

            $sent = $client->requests[0];
            $this->assertSame('POST', $sent->getMethod());
            $this->assertSame('/v1/storage/buckets/bucket-1/files', $sent->getUri()->getPath());
            $this->assertSame('project=example', $sent->getUri()->getQuery());
            $this->assertStringStartsWith('multipart/form-data; boundary=----AppwriteGraphQLRust', $sent->getHeaderLine('content-type'));
            $body = (string)$sent->getBody();
            $this->assertStringContainsString('name="fileId"' . "\r\n\r\n" . 'file-1', $body);
            $this->assertStringContainsString('name="permissions[0]"' . "\r\n\r\n" . 'read("any")', $body);
            $this->assertStringContainsString('name="file"; filename="logo.png"', $body);
            $this->assertStringContainsString("Content-Type: image/png\r\n\r\nhello-png-bytes", $body);
            $this->assertStringNotContainsString('name="folder"', $body);
            $this->assertSame('file-1', $result->{'$id'});
        } finally {
            @\unlink($tmpFile);
        }
    }

    public function testRustRawFieldRelaysBinaryHeadersAndChunksLargeBodies(): void
    {
        $payload = \str_repeat('A', 2_200_000);
        $incoming = new SwooleRequest();
        $incoming->header = ['x-appwrite-project' => 'example', 'accept' => 'image/avif,image/png'];
        $upstream = (new HttpResponse(200))
            ->withHeader('Content-Type', 'image/png')
            ->withHeader('Cache-Control', 'private, max-age=3888000')
            ->withHeader('Transfer-Encoding', 'chunked')
            ->withBody(new Stream($payload));
        $client = new CapturingClient([$upstream]);

        $swoole = new class () extends SwooleResponse {
            public int $statusCode = 0;

            /** @var array<string, string> */
            public array $headers = [];

            /** @var list<string> */
            public array $writes = [];

            public ?string $ended = null;

            public function status(int $http_code, string $reason = ''): bool
            {
                $this->statusCode = $http_code;
                return true;
            }

            public function header(string $key, array|string|\Stringable $value, bool $format = true): bool
            {
                $this->headers[\strtolower($key)] = \is_array($value) ? \implode(', ', $value) : (string)$value;
                return true;
            }

            public function write(string $content): bool
            {
                $this->writes[] = $content;
                return true;
            }

            public function end(?string $content = null): bool
            {
                $this->ended = $content ?? '';
                return true;
            }
        };

        $response = new Response($swoole);
        (new RustResolver('http://rust.test', $client))->resolveRaw(
            new Request($incoming),
            $response,
            'GET',
            '/v1/storage/buckets/:bucketId/files/:fileId/preview',
            ['bucketId' => 'b1', 'fileId' => 'f1', 'width' => 100],
        );

        $this->assertTrue($response->isSent());
        $this->assertSame(200, $response->getStatusCode());
        $this->assertSame(200, $swoole->statusCode);
        $this->assertSame('image/png', $swoole->headers['content-type']);
        $this->assertSame('private, max-age=3888000', $swoole->headers['cache-control']);
        $this->assertArrayNotHasKey('transfer-encoding', $swoole->headers);
        $this->assertCount(3, $swoole->writes);
        $this->assertSame($payload, \implode('', $swoole->writes) . $swoole->ended);
        $this->assertSame('image/avif,image/png', $client->requests[0]->getHeaderLine('accept'));
    }

    public function testRustRawFieldStreamsIncrementallyWhenClientSupportsResponseStreaming(): void
    {
        $events = [];
        $swoole = new class ($events) extends SwooleResponse {
            /** @param list<string> $events */
            public function __construct(public array &$events)
            {
            }

            public function status(int $http_code, string $reason = ''): bool
            {
                $this->events[] = "status:{$http_code}";
                return true;
            }

            public function header(string $key, array|string|\Stringable $value, bool $format = true): bool
            {
                $val = \is_array($value) ? \implode(', ', $value) : (string)$value;
                $this->events[] = 'header:' . \strtolower($key) . '=' . $val;
                return true;
            }

            public function write(string $content): bool
            {
                $this->events[] = 'write:' . \strlen($content);
                return true;
            }

            public function end(?string $content = null): bool
            {
                $this->events[] = 'end:' . \strlen($content ?? '');
                return true;
            }

            public function close(): bool
            {
                $this->events[] = 'close';
                return true;
            }
        };

        $streamingClient = new class () implements ClientInterface, ResponseStreamingClientInterface {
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

        $response = new Response($swoole);
        (new RustResolver('http://rust.test', $streamingClient))->resolveRaw(
            new Request(new SwooleRequest()),
            $response,
            'GET',
            '/v1/storage/buckets/:bucketId/files/:fileId/download',
            ['bucketId' => 'b1', 'fileId' => 'f1'],
        );

        $this->assertTrue($response->isSent());
        $this->assertSame([
            'status:200',
            'header:content-type=application/octet-stream',
            'write:700000',
            'write:700000',
            'write:200000',
            'end:0',
        ], $events);
    }

    public function testRustRawFieldAbortsInterruptedStreamWithClose(): void
    {
        $events = [];
        $swoole = new class ($events) extends SwooleResponse {
            /** @param list<string> $events */
            public function __construct(public array &$events)
            {
            }

            public function status(int $http_code, string $reason = ''): bool
            {
                $this->events[] = "status:{$http_code}";
                return true;
            }

            public function header(string $key, array|string|\Stringable $value, bool $format = true): bool
            {
                return true;
            }

            public function write(string $content): bool
            {
                $this->events[] = 'write:' . \strlen($content);
                return true;
            }

            public function end(?string $content = null): bool
            {
                $this->events[] = 'end';
                return true;
            }

            public function close(): bool
            {
                $this->events[] = 'close';
                return true;
            }
        };

        $failingStream = new class () implements ClientInterface, ResponseStreamingClientInterface {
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
                throw new \RuntimeException('Upstream dropped mid-stream');
            }
        };

        $response = new Response($swoole);
        (new RustResolver('http://rust.test', $failingStream))->resolveRaw(
            new Request(new SwooleRequest()),
            $response,
            'GET',
            '/v1/storage/buckets/:bucketId/files/:fileId/download',
            ['bucketId' => 'b1', 'fileId' => 'f1'],
        );

        $this->assertTrue($response->isSent());
        $this->assertSame(['status:200', 'write:700000', 'write:700000', 'close'], $events);
    }

    public function testRustRawFieldThrowsGraphQLExceptionOnApiError(): void
    {
        $client = new CapturingClient([
            new HttpResponse(404, body: new Stream(\json_encode(['code' => 404, 'message' => 'File not found']))),
        ]);
        $response = new Response(new SwooleResponse());

        $this->expectException(GQLException::class);
        $this->expectExceptionCode(404);
        $this->expectExceptionMessage('File not found');

        try {
            (new RustResolver('http://rust.test', $client))->resolveRaw(
                new Request(new SwooleRequest()),
                $response,
                'GET',
                '/v1/storage/buckets/:bucketId/files/:fileId/download',
                ['bucketId' => 'b1', 'fileId' => 'missing'],
            );
        } finally {
            $this->assertFalse($response->isSent());
        }
    }

    /**
     * run() leaves every runtime hook enabled and a reactor behind, so it gets a process of its own.
     */
    #[RunInSeparateProcess]
    public function testFieldsOfOneRequestNeverRunConcurrently(): void
    {
        $running = 0;
        $peak = 0;
        $completed = 0;

        $route = Http::get('/v1/mock/graphql/resolver-lock')
            ->hook(false)
            ->action(function () use (&$running, &$peak, &$completed): void {
                $running++;
                $peak = \max($peak, $running);
                Coroutine::sleep(self::FIELD_SECONDS);
                $running--;
                $completed++;
            });

        run(function () use ($route, &$completed): void {
            $server = new CoroutineServer();
            $http = new Http($server, 'UTC');
            $request = new Request(new SwooleRequest());
            $response = new Response(new SwooleResponse());

            $context = new Container($server->resources());
            $setRequestContext = require __DIR__ . '/../../../app/init/resources/request.php';
            $setRequestContext($context);
            $context->set('request', fn () => $request);
            $context->set('response', fn () => $response);
            $context->set('utopia', fn () => $http);
            Coroutine::getContext()[CoroutineServer::CONTEXT_KEY] = $context;

            $resolver = Resolvers::api($http, $route, Http::REQUEST_METHOD_GET);

            $resolver(null, [], null, null);
            $resolver(null, [], null, null);

            // The first field has finished and the second holds the lock when the third starts.
            Coroutine::sleep(self::FIELD_SECONDS * 1.5);
            $resolver(null, [], null, null);

            $deadline = \microtime(true) + 5;
            while ($completed < 3 && \microtime(true) < $deadline) {
                Coroutine::sleep(0.01);
            }
        });

        $this->assertSame(3, $completed, 'Every field resolves');
        $this->assertSame(1, $peak, 'Fields of one request run one at a time');
    }

    /**
     * A split deployment serves Storage, Avatars and Videos from an endpoint of their own.
     */
    #[RunInSeparateProcess]
    public function testRustFieldsPickTheEndpointOfTheirModule(): void
    {
        $seen = [];

        run(function () use (&$seen): void {
            Runtime::enableCoroutine(SWOOLE_HOOK_ALL);
            $servers = [];
            foreach (['_APP_RUST_GRAPHQL_ENDPOINT', '_APP_RUST_STORAGE_ENDPOINT'] as $endpoint) {
                $rust = new RustServer('127.0.0.1', 0);
                $rust->handle('/', function (SwooleRequest $request, SwooleResponse $response) use ($endpoint, &$seen): void {
                    $seen[$request->server['request_uri']] = $endpoint;
                    $response->header('Content-Type', 'application/json');
                    $response->end('{}');
                });
                \putenv("$endpoint=http://127.0.0.1:{$rust->port}");
                Coroutine::create($rust->start(...));
                $servers[] = $rust;
            }

            $server = new CoroutineServer();
            $http = new Http($server, 'UTC');
            $incoming = new SwooleRequest();
            $incoming->server = ['request_uri' => '/v1/graphql', 'request_method' => 'POST'];
            $incoming->header = [];
            $request = new Request($incoming);
            $response = new Response(new SwooleResponse());

            $context = new Container($server->resources());
            $setRequestContext = require __DIR__ . '/../../../app/init/resources/request.php';
            $setRequestContext($context);
            $context->set('request', fn () => $request);
            $context->set('response', fn () => $response);
            $context->set('utopia', fn () => $http);
            Coroutine::getContext()[CoroutineServer::CONTEXT_KEY] = $context;

            $modules = ['users', 'storage', 'avatars', 'videos', 'tokens', 'presences', 'notifications'];
            foreach ($modules as $module) {
                $route = (new Route(Http::REQUEST_METHOD_GET, "/v1/$module/mock"))->label('graphql.rust', $module);
                Resolvers::api($http, $route, Http::REQUEST_METHOD_GET)(null, [], null, null);
            }

            $deadline = \microtime(true) + 5;
            while (\count($seen) < \count($modules) && \microtime(true) < $deadline) {
                Coroutine::sleep(0.01);
            }
            foreach ($servers as $rust) {
                $rust->shutdown();
            }
        });

        \ksort($seen);
        $this->assertSame([
            '/v1/avatars/mock' => '_APP_RUST_STORAGE_ENDPOINT',
            '/v1/notifications/mock' => '_APP_RUST_GRAPHQL_ENDPOINT',
            '/v1/presences/mock' => '_APP_RUST_GRAPHQL_ENDPOINT',
            '/v1/storage/mock' => '_APP_RUST_STORAGE_ENDPOINT',
            '/v1/tokens/mock' => '_APP_RUST_STORAGE_ENDPOINT',
            '/v1/users/mock' => '_APP_RUST_GRAPHQL_ENDPOINT',
            '/v1/videos/mock' => '_APP_RUST_STORAGE_ENDPOINT',
        ], $seen);
    }

    /**
     * The organization comes from the matched route. The outer /v1/graphql request resolves it
     * first (the CORS and key checks read it), so a field has to rebuild it, and the key built
     * from it, for its own route instead of reading the outer request's.
     */
    #[RunInSeparateProcess]
    public function testFieldsResolveTheOrganizationFromTheirOwnRoute(): void
    {
        $seen = [];

        $route = Http::get('/v1/mock/graphql/organization')
            ->hook(false)
            ->inject('team')
            ->inject('apiKey')
            ->action(function (string $team, string $apiKey) use (&$seen): void {
                $seen[] = [$team, $apiKey];
            });

        run(function () use ($route, &$seen): void {
            $server = new CoroutineServer();
            $http = new Http($server, 'UTC');
            $swooleRequest = new SwooleRequest();
            $swooleRequest->server = ['request_uri' => '/v1/graphql', 'request_method' => 'POST'];
            $request = new Request($swooleRequest);
            $response = new Response(new SwooleResponse());

            $context = new Container($server->resources());
            $setRequestContext = require __DIR__ . '/../../../app/init/resources/request.php';
            $setRequestContext($context);
            $context->set('request', fn () => $request);
            $context->set('response', fn () => $response);
            $context->set('utopia', fn () => $http);
            $context->set('team', fn (Request $request): string => 'team for ' . $request->getURI(), ['request']);
            $context->set('apiKey', fn (string $team): string => "key for $team", ['team']);
            Coroutine::getContext()[CoroutineServer::CONTEXT_KEY] = $context;

            $this->assertSame('key for team for /v1/graphql', $context->get('apiKey'));

            $resolver = Resolvers::api($http, $route, Http::REQUEST_METHOD_GET);
            $resolver(null, [], null, null);

            $deadline = \microtime(true) + 5;
            while ($seen === [] && \microtime(true) < $deadline) {
                Coroutine::sleep(0.01);
            }

            $this->assertSame('key for team for /v1/graphql', $context->get('apiKey'), 'The outer request keeps its own organization');
        });

        $this->assertSame([['team for /v1/mock/graphql/organization', 'key for team for /v1/mock/graphql/organization']], $seen);
    }

    /**
     * A field's hooks can disable authorization for its own route (the admin branch of the
     * shared API hook does). The fields after it share the request's Authorization, so the
     * status has to end with the field, as its roles do, or a later field runs unchecked.
     */
    #[RunInSeparateProcess]
    public function testAuthorizationDisabledByAFieldEndsWithThatField(): void
    {
        $seen = [];

        $disabling = Http::get('/v1/mock/graphql/authorization-disable')
            ->hook(false)
            ->inject('authorization')
            ->action(function (Authorization $authorization) use (&$seen): void {
                $authorization->setStatus(false);
                $seen[] = 'disabled';
            });

        $reading = Http::get('/v1/mock/graphql/authorization-read')
            ->hook(false)
            ->inject('authorization')
            ->action(function (Authorization $authorization) use (&$seen): void {
                $seen[] = $authorization->getStatus() ? 'enabled' : 'disabled';
            });

        $failing = Http::get('/v1/mock/graphql/authorization-fail')
            ->hook(false)
            ->inject('authorization')
            ->action(function (Authorization $authorization): void {
                $authorization->setStatus(false);
                throw new \Exception('field failed');
            });

        run(function () use ($disabling, $reading, $failing, &$seen): void {
            $server = new CoroutineServer();
            $http = new Http($server, 'UTC');
            $request = new Request(new SwooleRequest());
            $response = new Response(new SwooleResponse());

            $context = new Container($server->resources());
            $setRequestContext = require __DIR__ . '/../../../app/init/resources/request.php';
            $setRequestContext($context);
            $context->set('request', fn () => $request);
            $context->set('response', fn () => $response);
            $context->set('utopia', fn () => $http);
            Coroutine::getContext()[CoroutineServer::CONTEXT_KEY] = $context;

            /** @var Authorization $authorization */
            $authorization = $context->get('authorization');
            $authorization->enable();

            $wait = function (int $count) use (&$seen): void {
                $deadline = \microtime(true) + 5;
                while (\count($seen) < $count && \microtime(true) < $deadline) {
                    Coroutine::sleep(0.01);
                }
            };

            Resolvers::api($http, $disabling, Http::REQUEST_METHOD_GET)(null, [], null, null);
            $wait(1);
            Resolvers::api($http, $reading, Http::REQUEST_METHOD_GET)(null, [], null, null);
            $wait(2);

            $this->assertTrue($authorization->getStatus(), 'The request keeps authorization enabled after a field disables it');

            Resolvers::api($http, $failing, Http::REQUEST_METHOD_GET)(null, [], null, null);
            Coroutine::sleep(0.05);
            Resolvers::api($http, $reading, Http::REQUEST_METHOD_GET)(null, [], null, null);
            $wait(3);

            $this->assertTrue($authorization->getStatus(), 'A failing field restores authorization too');
        });

        $this->assertSame(['disabled', 'enabled', 'enabled'], $seen);
    }
}
