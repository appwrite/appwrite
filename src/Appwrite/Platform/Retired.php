<?php

namespace Appwrite\Platform;

use Appwrite\Utopia\Request;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\ResponseInterface;
use Swoole\Http\Response as SwooleResponse;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Client\Psr18\ResponseStreamingClientInterface;
use Utopia\Http\Router;
use Utopia\Psr7\Request\Factory;
use Utopia\System\System;

/**
 * The modules and routes with no PHP code left: the Rust API serves them (`appwrite_server::RETIRED`, which
 * crates/appwrite/server/tests/labels.rs holds to this list).
 *
 * A proxy sends their routes to the Rust API. What still reaches this process for one of them
 * came from inside the network (the migrations worker, a build, a function that calls
 * `http://appwrite/v1`), so it is sent on to the Rust API as it arrived and answered with what
 * the Rust API answers.
 */
final class Retired
{
    public const array MODULES = ['users', 'storage', 'teams', 'locale', 's3', 'avatars', 'messaging', 'videos', 'tokens', 'presences', 'notifications'];

    /**
     * Routes retired one by one, as `METHOD path`, the form `_APP_RUST_FALLBACK_RETIRED` takes:
     * the list appwrite-server reads too. A module with routes there is retired for these alone,
     * whether or not `MODULES` names it. A `:` segment matches any one segment, and HEAD is
     * served as GET.
     */
    private const string ROUTES = __DIR__ . '/../../../app/config/retired-routes.json';

    /** Set by the Rust API on what it declines to this process: never sent back. */
    private const string DECLINED = 'x-appwrite-fallback';

    /** Stay below Swoole's 2 MiB default `buffer_output_size` when relaying large downloads. */
    private const int WRITE_CHUNK_SIZE = 1_048_576;

    private const array HOP = [
        'connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization', 'proxy-connection',
        'te', 'trailer', 'transfer-encoding', 'upgrade', 'content-length',
    ];

    private ClientInterface $client;

    public function __construct(private readonly string $endpoint, ?ClientInterface $client = null)
    {
        $this->client = $client ?? (new Client(new CurlAdapter(options: [CURLOPT_PATH_AS_IS => true])))
            ->withConnectTimeout(3)
            ->withTimeout(120);
    }

    /** Whether `$request` is for a retired module or route and did not come from the Rust API. */
    public static function serves(Request $request): bool
    {
        if ($request->getHeaderLine(self::DECLINED) !== '') {
            return false;
        }

        $uri = self::path($request);
        $module = self::module($uri);
        if ($module === null) {
            return false;
        }

        $routes = \array_filter(self::routes(), static fn (string $route): bool => self::module(\explode(' ', $route, 2)[1]) === $module);

        return $routes === []
            ? \in_array($module, self::MODULES, true)
            : self::matches($routes, $request->getMethod(), $uri) && !self::registered($request->getMethod(), $uri);
    }

    /**
     * Whether PHP has a route of this very path. It is not a retired one, even where a retired
     * `:param` route has its shape, as an edition's `/v1/account/sessions/sso` does `sessions/:sessionId`.
     */
    private static function registered(string $method, string $uri): bool
    {
        $match = Router::match($method === 'HEAD' ? 'GET' : $method, $uri);
        $path = $match?->route->getPath() ?? '';

        // A literal path or alias reads no params; a wildcard reads none either, but is no such path.
        return $match?->params === [] && \str_starts_with($path, '/v1/') && !\str_contains($path, '*');
    }

    /** @return array<string> */
    public static function routes(): array
    {
        static $routes = null;

        return $routes ??= \json_decode((string) \file_get_contents(self::ROUTES), true, flags: JSON_THROW_ON_ERROR);
    }

    /** The request's URI without a query. */
    private static function path(Request $request): string
    {
        return \explode('?', $request->getURI(), 2)[0];
    }

    /** The module `$uri` is under. Empty segments are left out, as the router does: `/v1//locale` is `/v1/locale`. */
    private static function module(string $uri): ?string
    {
        $segments = \array_values(\array_filter(\explode('/', $uri), static fn (string $segment): bool => $segment !== ''));

        return ($segments[0] ?? '') === 'v1' ? $segments[1] ?? null : null;
    }

    /**
     * Whether one of `$routes` is `$method` on `$uri`. A path with an empty segment is none of them.
     *
     * @param array<string> $routes
     */
    private static function matches(array $routes, string $method, string $uri): bool
    {
        if (\str_contains($uri, '//')) {
            return false;
        }

        $method = $method === 'HEAD' ? 'GET' : $method;
        $segments = \explode('/', \rtrim($uri, '/'));

        return \array_any($routes, static function (string $route) use ($method, $segments): bool {
            [$verb, $path] = \explode(' ', $route, 2);
            $pattern = \explode('/', $path);

            return $verb === $method
                && \count($pattern) === \count($segments)
                && \array_all($pattern, static fn (string $part, int $index): bool => \str_starts_with($part, ':') || $part === $segments[$index]);
        });
    }

    /** Returns the Rust API endpoint for `$request`, supporting split Storage deployments. */
    public static function endpoint(Request $request): string
    {
        if (\in_array(self::module(self::path($request)), ['storage', 's3', 'avatars', 'videos', 'tokens'], true)) {
            return System::getEnv('_APP_RUST_STORAGE_ENDPOINT', '') ?: System::getEnv('_APP_RUST_GRAPHQL_ENDPOINT', '');
        }

        return System::getEnv('_APP_RUST_GRAPHQL_ENDPOINT', '');
    }

    /** Answers `$request` with the Rust API's response to it, or 502 when it cannot be reached. */
    public function forward(Request $request, SwooleResponse $response): int
    {
        $headers = $request->getHeaders();
        $connection = \explode(',', \strtolower($request->getHeaderLine('connection')));
        // `Accept-Encoding` is the caller's, or `identity`: the client then leaves the reply's
        // encoding alone, and it is relayed as the Rust API sent it.
        foreach ([...self::HOP, ...$connection] as $name) {
            unset($headers[\trim($name)]);
        }

        $headers['accept-encoding'] ??= ['identity'];

        $peer = $request->getServer('remote_addr');
        if ($peer) {
            $chain = \implode(', ', (array) ($headers['x-forwarded-for'] ?? []));
            $headers['x-forwarded-for'] = [$chain === '' ? $peer : $chain . ', ' . $peer];
        }

        $rawUri = $request->getURI();
        $query = (string) $request->getServer('query_string', '');
        if ($query !== '' && !\str_contains($rawUri, '?')) {
            $rawUri .= '?' . $query;
        }
        $uri = \rtrim($this->endpoint, '/') . $rawUri;
        $preserveContentLength = $request->getMethod() === 'HEAD';

        try {
            $body = $request->getRawPayload();
            $contentType = $request->getHeaderLine('content-type', 'application/json');

            if ($body === '' && \str_starts_with(\strtolower($contentType), 'multipart/form-data')) {
                [$body, $contentType] = self::encodeMultipart($request);
                $headers['content-type'] = [$contentType];
            }

            $outgoing = $body === ''
                ? (new Factory())->createRequest($request->getMethod(), $uri)
                : (new Factory())->body($request->getMethod(), $uri, $body, $contentType);
            // Apply Host after the URI is set, which replaces the Host header.
            foreach ($headers as $name => $values) {
                $outgoing = $outgoing->withHeader($name, $values);
            }
        } catch (\Throwable $error) {
            \error_log('Forwarding ' . $request->getURI() . ' to the Rust API failed: ' . $error::class);
            return self::sendUnavailable($response);
        }

        if ($this->client instanceof ResponseStreamingClientInterface && $this->client->supportsResponseStreaming()) {
            $meta = null;
            $flushed = false;
            $status = 502;
            $buffer = '';
            $onResponse = static function (ResponseInterface $answer) use (&$meta, &$status): void {
                $meta = $answer;
                $status = $answer->getStatusCode();
            };
            $writeChunk = static function (string $chunk) use ($response, &$meta, &$flushed, &$buffer, $preserveContentLength): void {
                if ($chunk === '') {
                    return;
                }
                if ($flushed) {
                    self::writeChunks($response, $chunk);
                    return;
                }
                if (\strlen($buffer) + \strlen($chunk) <= self::WRITE_CHUNK_SIZE) {
                    $buffer .= $chunk;
                    return;
                }
                if ($meta !== null) {
                    self::writeResponseHeaders($meta, $response, $preserveContentLength);
                }
                $flushed = true;
                if ($buffer !== '') {
                    self::writeChunks($response, $buffer);
                    $buffer = '';
                }
                self::writeChunks($response, $chunk);
            };

            try {
                $answer = $this->client->stream($outgoing, $writeChunk, $onResponse);
                $status = $answer->getStatusCode();
                if ($flushed) {
                    $response->end();
                } else {
                    self::writeResponseHeaders($meta ?? $answer, $response, $preserveContentLength);
                    $response->end($buffer);
                }

                return $status;
            } catch (\Throwable $error) {
                \error_log('Forwarding ' . $request->getURI() . ' to the Rust API failed: ' . $error::class);
                if ($flushed) {
                    $response->close();
                    return $status;
                }

                return self::sendUnavailable($response);
            }
        }

        try {
            $answer = $this->client->sendRequest($outgoing);
        } catch (\Throwable $error) {
            \error_log('Forwarding ' . $request->getURI() . ' to the Rust API failed: ' . $error::class);
            return self::sendUnavailable($response);
        }

        self::writeResponseHeaders($answer, $response, $preserveContentLength);
        $reply = (string) $answer->getBody();
        if (\strlen($reply) <= self::WRITE_CHUNK_SIZE) {
            $response->end($reply);
        } else {
            self::writeChunks($response, $reply);
            $response->end();
        }

        return $answer->getStatusCode();
    }

    private static function sendUnavailable(SwooleResponse $response): int
    {
        $response->status(502);
        $response->header('Content-Type', 'application/json');
        $response->end(\json_encode([
            'message' => 'The Rust API, which serves this route, could not be reached.',
            'code' => 502,
            'type' => 'general_server_error',
        ]));

        return 502;
    }

    private static function writeResponseHeaders(ResponseInterface $answer, SwooleResponse $response, bool $preserveContentLength = false): void
    {
        $response->status($answer->getStatusCode());
        foreach ($answer->getHeaders() as $name => $values) {
            $name = \strtolower((string) $name);
            if (\in_array($name, self::HOP, true) && !($preserveContentLength && $name === 'content-length')) {
                continue;
            }
            // A header sent more than once stays on lines of its own.
            $values = \array_map('strval', (array) $values);
            $response->header($name, \count($values) === 1 ? $values[0] : $values);
        }
    }

    private static function writeChunks(SwooleResponse $response, string $body): void
    {
        $length = \strlen($body);
        if ($length <= self::WRITE_CHUNK_SIZE) {
            $response->write($body);
            return;
        }

        for ($offset = 0; $offset < $length; $offset += self::WRITE_CHUNK_SIZE) {
            $response->write(\substr($body, $offset, self::WRITE_CHUNK_SIZE));
        }
    }

    /**
     * Rebuilds a `multipart/form-data` payload from Swoole's parsed `$post` and `$files` maps.
     *
     * @return array{0: string, 1: string}
     */
    private static function encodeMultipart(Request $request): array
    {
        $boundary = '----AppwriteRetiredForward' . \bin2hex(\random_bytes(16));
        $swoole = $request->getSwooleRequest();
        $parts = '';

        foreach ((array) ($swoole->post ?? []) as $name => $value) {
            self::appendField($parts, $boundary, (string) $name, $value);
        }

        foreach ((array) ($swoole->files ?? []) as $name => $file) {
            if (\is_array($file)) {
                self::appendFile($parts, $boundary, (string) $name, $file);
            }
        }

        $parts .= "--{$boundary}--\r\n";

        return [$parts, "multipart/form-data; boundary={$boundary}"];
    }

    private static function appendField(string &$parts, string $boundary, string $name, mixed $value): void
    {
        if (\is_array($value)) {
            foreach ($value as $key => $nested) {
                self::appendField($parts, $boundary, "{$name}[{$key}]", $nested);
            }

            return;
        }

        $safeName = \str_replace(["\r", "\n", '"'], '', $name);
        $parts .= "--{$boundary}\r\n"
            . "Content-Disposition: form-data; name=\"{$safeName}\"\r\n\r\n"
            . (string) $value . "\r\n";
    }

    /**
     * @param array<string, mixed> $file
     */
    private static function appendFile(string &$parts, string $boundary, string $name, array $file): void
    {
        $tmpName = $file['tmp_name'] ?? '';
        $filename = (string) ($file['name'] ?? '');
        $mimeType = (string) ($file['type'] ?? 'application/octet-stream');

        if (!\is_string($tmpName) || $tmpName === '' || !\is_file($tmpName)) {
            return;
        }

        $contents = \file_get_contents($tmpName);
        if ($contents === false) {
            return;
        }

        $safeName = \str_replace(["\r", "\n", '"'], '', $name);
        $safeFilename = \str_replace(["\r", "\n", '"'], '', $filename);
        $safeType = \str_replace(["\r", "\n"], '', $mimeType !== '' ? $mimeType : 'application/octet-stream');

        $parts .= "--{$boundary}\r\n"
            . "Content-Disposition: form-data; name=\"{$safeName}\"; filename=\"{$safeFilename}\"\r\n"
            . "Content-Type: {$safeType}\r\n\r\n"
            . $contents . "\r\n";
    }
}
