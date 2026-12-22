<?php

namespace Appwrite\GraphQL;

use Appwrite\GraphQL\Exception as GQLException;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Swoole\Http\Response as SwooleResponse;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Client\Psr18\ResponseStreamingClientInterface;
use Utopia\Psr7\Request\Factory;

final class RustResolver
{
    /** Stay below Swoole's 2 MiB default `buffer_output_size` when relaying large downloads. */
    private const int WRITE_CHUNK_SIZE = 1_048_576;

    private const QUERY_CONTEXT = [
        'project', 'mode', 'environment',
        'impersonateuserid', 'impersonateUserId',
        'impersonateemail', 'impersonateEmail',
        'impersonatephone', 'impersonatePhone',
    ];

    private const DROP_HEADERS = [
        'connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization',
        'proxy-connection', 'te', 'trailer', 'transfer-encoding', 'upgrade',
        'content-length', 'content-type', 'accept-encoding', 'x-appwrite-fallback',
    ];

    private const REPLY_HOP = [
        'connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization',
        'proxy-connection', 'te', 'trailer', 'transfer-encoding', 'upgrade', 'content-length',
    ];

    private ClientInterface $client;

    public function __construct(private string $endpoint, ?ClientInterface $client = null)
    {
        $this->client = $client ?? (new Client(new CurlAdapter(options: [CURLOPT_PATH_AS_IS => true])))
            ->withConnectTimeout(3)
            ->withTimeout(60);
    }

    /**
     * @param array<string, mixed> $args
     * @param list<string> $objects Arguments to send as JSON objects, so an empty one stays `{}`.
     * @return \stdClass|null The decoded reply, or null when Rust answered 204.
     */
    public function resolve(
        Request $request,
        string $method,
        string $path,
        array $args,
        array $objects = [],
        bool $multipart = false,
        ?Response $outer = null,
    ): ?\stdClass {
        try {
            $outgoing = $this->buildRequest($request, $method, $path, $args, $objects, $multipart);
            $response = $this->client->sendRequest($outgoing);
            $status = $response->getStatusCode();
            $content = (string)$response->getBody();
            // No content: the GraphQL reply is empty, as when a route in this process sends none.
            if ($status === 204 && $content === '') {
                return null;
            }

            $payload = \json_decode($content, flags: JSON_THROW_ON_ERROR);
            if (!$payload instanceof \stdClass) {
                throw new \UnexpectedValueException();
            }
            if ($status >= 200 && $status < 300) {
                // Guest invitation acceptance also establishes a session on the GraphQL response.
                if ($outer !== null && $method === 'PATCH' && $path === '/v1/teams/:teamId/memberships/:membershipId/status') {
                    foreach ($response->getHeader('Set-Cookie') as $cookie) {
                        $outer->addHeader('Set-Cookie', $cookie);
                    }
                    if ($response->hasHeader('X-Fallback-Cookies')) {
                        $outer->removeHeader('X-Fallback-Cookies');
                        foreach ($response->getHeader('X-Fallback-Cookies') as $value) {
                            $outer->addHeader('X-Fallback-Cookies', $value);
                        }
                    }
                }
                return $payload;
            }
            if (!\is_string($payload->message ?? null) || !\is_int($payload->code ?? null)) {
                throw new \UnexpectedValueException();
            }
        } catch (\Throwable $e) {
            \error_log('GraphQL Rust request failed: ' . $e::class);
            throw new GQLException(message: 'Failed to resolve GraphQL field.', code: 500);
        }

        throw new GQLException(message: $payload->message, code: $payload->code);
    }

    /**
     * Resolves a raw/binary endpoint (such as file download, view, or preview), streaming the
     * Rust API's response directly to the Swoole response and marking `$response` sent.
     *
     * @param array<string, mixed> $args
     */
    public function resolveRaw(
        Request $request,
        Response $response,
        string $method,
        string $path,
        array $args,
    ): void {
        $swoole = $response->getSwooleResponse();

        if ($this->client instanceof ResponseStreamingClientInterface && $this->client->supportsResponseStreaming()) {
            $meta = null;
            $flushed = false;
            $success = false;
            $status = 0;
            $buffer = '';
            $errorBody = '';
            $onResponse = static function (ResponseInterface $answer) use (&$meta, &$success, &$status): void {
                $meta = $answer;
                $status = $answer->getStatusCode();
                $success = $status >= 200 && $status < 300;
            };
            $sink = static function (string $chunk) use ($swoole, &$meta, &$flushed, &$success, &$buffer, &$errorBody): void {
                if ($chunk === '') {
                    return;
                }
                if (!$success) {
                    $errorBody .= $chunk;
                    return;
                }
                if ($flushed) {
                    self::writeChunks($swoole, $chunk);
                    return;
                }
                if (\strlen($buffer) + \strlen($chunk) <= self::WRITE_CHUNK_SIZE) {
                    $buffer .= $chunk;
                    return;
                }
                if ($meta !== null) {
                    self::writeResponseHeaders($meta, $swoole);
                }
                $flushed = true;
                if ($buffer !== '') {
                    self::writeChunks($swoole, $buffer);
                    $buffer = '';
                }
                self::writeChunks($swoole, $chunk);
            };

            try {
                $outgoing = $this->buildRequest($request, $method, $path, $args);
                $answer = $this->client->stream($outgoing, $sink, $onResponse);
                $status = $answer->getStatusCode();
                if ($status >= 200 && $status < 300) {
                    if ($flushed) {
                        $swoole->end();
                    } else {
                        self::writeResponseHeaders($meta ?? $answer, $swoole);
                        $swoole->end($buffer);
                    }
                    $response->setStatusCode($status)->setSent(true);
                    return;
                }

                $payload = \json_decode($errorBody, flags: JSON_THROW_ON_ERROR);
                if (!$payload instanceof \stdClass || !\is_string($payload->message ?? null) || !\is_int($payload->code ?? null)) {
                    throw new \UnexpectedValueException();
                }
            } catch (\Throwable $e) {
                \error_log('GraphQL Rust request failed: ' . $e::class);
                if ($flushed) {
                    $swoole->close();
                    $response->setStatusCode($status)->setSent(true);
                    return;
                }
                throw new GQLException(message: 'Failed to resolve GraphQL field.', code: 500);
            }

            throw new GQLException(message: $payload->message, code: $payload->code);
        }

        try {
            $outgoing = $this->buildRequest($request, $method, $path, $args);
            $answer = $this->client->sendRequest($outgoing);
            $status = $answer->getStatusCode();
            $content = (string)$answer->getBody();
            if ($status >= 200 && $status < 300) {
                self::writeResponseHeaders($answer, $swoole);
                if (\strlen($content) <= self::WRITE_CHUNK_SIZE) {
                    $swoole->end($content);
                } else {
                    self::writeChunks($swoole, $content);
                    $swoole->end();
                }

                $response->setStatusCode($status)->setSent(true);
                return;
            }

            $payload = \json_decode($content, flags: JSON_THROW_ON_ERROR);
            if (!$payload instanceof \stdClass || !\is_string($payload->message ?? null) || !\is_int($payload->code ?? null)) {
                throw new \UnexpectedValueException();
            }
        } catch (\Throwable $e) {
            \error_log('GraphQL Rust request failed: ' . $e::class);
            throw new GQLException(message: 'Failed to resolve GraphQL field.', code: 500);
        }

        throw new GQLException(message: $payload->message, code: $payload->code);
    }

    private static function writeResponseHeaders(ResponseInterface $answer, SwooleResponse $swoole): void
    {
        $swoole->status($answer->getStatusCode());
        foreach ($answer->getHeaders() as $name => $values) {
            $name = \strtolower((string)$name);
            if (\in_array($name, self::REPLY_HOP, true)) {
                continue;
            }
            $values = \array_map('strval', (array)$values);
            if ($name === 'set-cookie') {
                foreach ($values as $cookie) {
                    $swoole->rawcookie($cookie);
                }
                continue;
            }
            $swoole->header($name, \implode(', ', $values));
        }
    }

    private static function writeChunks(SwooleResponse $swoole, string $body): void
    {
        $length = \strlen($body);
        if ($length <= self::WRITE_CHUNK_SIZE) {
            $swoole->write($body);
            return;
        }

        for ($offset = 0; $offset < $length; $offset += self::WRITE_CHUNK_SIZE) {
            $swoole->write(\substr($body, $offset, self::WRITE_CHUNK_SIZE));
        }
    }

    /**
     * @param array<string, mixed> $args
     * @param list<string> $objects
     */
    private function buildRequest(
        Request $request,
        string $method,
        string $path,
        array $args,
        array $objects = [],
        bool $multipart = false,
    ): RequestInterface {
        $segments = \explode('/', $path);
        foreach ($segments as $index => $segment) {
            if (\str_starts_with($segment, ':')) {
                $key = \substr($segment, 1);
                $segments[$index] = \rawurlencode($args[$key]);
                unset($args[$key]);
            }
        }

        // Outer query parameters such as search and queries must never override field arguments.
        $context = [];
        foreach (self::QUERY_CONTEXT as $name) {
            $value = $request->getQuery($name);
            if (\is_string($value) && $value !== '') {
                $context[$name] = $value;
            }
        }

        $headers = $request->getHeaders();
        $connection = \explode(',', \strtolower($request->getHeaderLine('connection')));
        foreach ([...self::DROP_HEADERS, ...$connection] as $name) {
            unset($headers[\trim($name)]);
        }

        $peer = $request->getServer('remote_addr');
        if ($peer) {
            $chain = \implode(', ', $headers['x-forwarded-for'] ?? []);
            $headers['x-forwarded-for'] = [$chain === '' ? $peer : $chain . ', ' . $peer];
        }
        $headers['x-appwrite-source'] = ['graphql'];

        $uri = \rtrim($this->endpoint, '/') . \implode('/', $segments);
        // Apply Host after the URI is set, which replaces the Host header.
        if ($method === 'GET') {
            $outgoing = (new Factory())->query($method, $uri, \array_merge($args, $context));
        } elseif ($multipart || self::hasUploadedFile($args)) {
            [$body, $contentType] = self::encodeMultipart($args);
            $uri .= $context === [] ? '' : '?' . \http_build_query($context);
            $outgoing = (new Factory())->body($method, $uri, $body, $contentType);
        } else {
            $body = [];
            foreach ($args as $name => $value) {
                if ($value !== null) {
                    $body[$name] = $value === [] && \in_array($name, $objects, true) ? new \stdClass() : $value;
                }
            }
            $uri .= $context === [] ? '' : '?' . \http_build_query($context);
            $outgoing = $body === []
                ? (new Factory())->createRequest($method, $uri)
                : (new Factory())->json($method, $uri, $body);
        }
        foreach ($headers as $name => $values) {
            $outgoing = $outgoing->withHeader($name, $values);
        }

        return $outgoing;
    }

    /**
     * @param array<string, mixed> $args
     */
    private static function hasUploadedFile(array $args): bool
    {
        foreach ($args as $value) {
            if (self::isUploadedFile($value)) {
                return true;
            }
        }

        return false;
    }

    private static function isUploadedFile(mixed $value): bool
    {
        return \is_array($value)
            && isset($value['tmp_name'], $value['name'])
            && \is_string($value['tmp_name'])
            && \is_string($value['name']);
    }

    /**
     * @param array<string, mixed> $args
     * @return array{0: string, 1: string}
     */
    private static function encodeMultipart(array $args): array
    {
        $boundary = '----AppwriteGraphQLRust' . \bin2hex(\random_bytes(16));
        $parts = '';

        foreach ($args as $name => $value) {
            if ($value === null) {
                continue;
            }
            if (self::isUploadedFile($value)) {
                self::appendFile($parts, $boundary, (string)$name, $value);
                continue;
            }
            self::appendField($parts, $boundary, (string)$name, $value);
        }

        $parts .= "--{$boundary}--\r\n";

        return [$parts, "multipart/form-data; boundary={$boundary}"];
    }

    private static function appendField(string &$parts, string $boundary, string $name, mixed $value): void
    {
        if (\is_array($value)) {
            foreach ($value as $key => $nested) {
                if ($nested === null) {
                    continue;
                }
                self::appendField($parts, $boundary, "{$name}[{$key}]", $nested);
            }
            return;
        }

        $encoded = \is_bool($value) ? ($value ? 'true' : 'false') : (string)$value;
        $safeName = \str_replace(["\r", "\n", '"'], '', $name);
        $parts .= "--{$boundary}\r\n"
            . "Content-Disposition: form-data; name=\"{$safeName}\"\r\n\r\n"
            . $encoded . "\r\n";
    }

    /**
     * @param array<string, mixed> $file
     */
    private static function appendFile(string &$parts, string $boundary, string $name, array $file): void
    {
        $tmpName = $file['tmp_name'] ?? '';
        if (!\is_string($tmpName) || $tmpName === '' || !\is_file($tmpName)) {
            return;
        }
        $contents = \file_get_contents($tmpName);
        if ($contents === false) {
            return;
        }

        $safeName = \str_replace(["\r", "\n", '"'], '', $name);
        $safeFilename = \str_replace(["\r", "\n", '"'], '', (string)($file['name'] ?? ''));
        $mimeType = (string)($file['type'] ?? 'application/octet-stream');
        $safeType = \str_replace(["\r", "\n"], '', $mimeType !== '' ? $mimeType : 'application/octet-stream');

        $parts .= "--{$boundary}\r\n"
            . "Content-Disposition: form-data; name=\"{$safeName}\"; filename=\"{$safeFilename}\"\r\n"
            . "Content-Type: {$safeType}\r\n\r\n"
            . $contents . "\r\n";
    }
}
