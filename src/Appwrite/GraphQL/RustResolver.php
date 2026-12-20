<?php

namespace Appwrite\GraphQL;

use Appwrite\GraphQL\Exception as GQLException;
use Appwrite\Utopia\Request;
use Psr\Http\Client\ClientInterface;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Psr7\Request\Factory;

final class RustResolver
{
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

    private ClientInterface $client;

    public function __construct(private string $endpoint, ?ClientInterface $client = null)
    {
        $this->client = $client ?? (new Client(new CurlAdapter(options: [CURLOPT_PATH_AS_IS => true])))
            ->withConnectTimeout(3)
            ->withTimeout(30);
    }

    /**
     * @param array<string, mixed> $args
     * @param list<string> $objects Arguments to send as JSON objects, so an empty one stays `{}`.
     * @return \stdClass|null The decoded reply, or null when Rust answered 204.
     */
    public function resolve(Request $request, string $method, string $path, array $args, array $objects = []): ?\stdClass
    {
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
        try {
            // Apply Host after the URI is set, which replaces the Host header.
            if ($method === 'GET') {
                $outgoing = (new Factory())->query($method, $uri, \array_merge($args, $context));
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
}
