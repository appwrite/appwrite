<?php

namespace Appwrite\Platform;

use Appwrite\Utopia\Request;
use Psr\Http\Client\ClientInterface;
use Swoole\Http\Response as SwooleResponse;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Psr7\Request\Factory;

/**
 * The modules with no PHP code left: the Rust API serves them (`appwrite_server::RETIRED`, which
 * crates/appwrite/server/tests/labels.rs holds to this list).
 *
 * A proxy sends their routes to the Rust API. What still reaches this process for one of them
 * came from inside the network (the migrations worker, a build, a function that calls
 * `http://appwrite/v1`), so it is sent on to the Rust API as it arrived and answered with what
 * the Rust API answers.
 */
final class Retired
{
    public const array MODULES = ['users'];

    /** Set by the Rust API on what it declines to this process: never sent back. */
    private const string DECLINED = 'x-appwrite-fallback';

    private const array HOP = [
        'connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization', 'proxy-connection',
        'te', 'trailer', 'transfer-encoding', 'upgrade', 'content-length',
    ];

    private ClientInterface $client;

    public function __construct(private readonly string $endpoint, ?ClientInterface $client = null)
    {
        $this->client = $client ?? (new Client(new CurlAdapter(options: [CURLOPT_PATH_AS_IS => true])))
            ->withConnectTimeout(3)
            ->withTimeout(60);
    }

    /** Whether `$request` is for a retired module and did not come from the Rust API. */
    public static function serves(Request $request): bool
    {
        if ($request->getHeaderLine(self::DECLINED) !== '') {
            return false;
        }

        $uri = $request->getURI();
        foreach (self::MODULES as $module) {
            if ($uri === "/v1/$module" || \str_starts_with($uri, "/v1/$module/")) {
                return true;
            }
        }

        return false;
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

        $query = (string) $request->getServer('query_string', '');
        $uri = \rtrim($this->endpoint, '/') . $request->getURI() . ($query === '' ? '' : '?' . $query);

        try {
            $body = $request->getRawPayload();
            $outgoing = $body === ''
                ? (new Factory())->createRequest($request->getMethod(), $uri)
                : (new Factory())->body($request->getMethod(), $uri, $body, $request->getHeaderLine('content-type', 'application/json'));
            // Apply Host after the URI is set, which replaces the Host header.
            foreach ($headers as $name => $values) {
                $outgoing = $outgoing->withHeader($name, $values);
            }

            $answer = $this->client->sendRequest($outgoing);
        } catch (\Throwable $error) {
            \error_log('Forwarding ' . $request->getURI() . ' to the Rust API failed: ' . $error::class);
            $response->status(502);
            $response->header('Content-Type', 'application/json');
            $response->end(\json_encode([
                'message' => 'The Rust API, which serves this route, could not be reached.',
                'code' => 502,
                'type' => 'general_server_error',
            ]));

            return 502;
        }

        $response->status($answer->getStatusCode());
        foreach ($answer->getHeaders() as $name => $values) {
            $name = \strtolower((string) $name);
            if (\in_array($name, self::HOP, true)) {
                continue;
            }
            // PSR-7 gives every header as a list; Swoole takes a string, and a cookie is one header line each.
            $values = \array_map('strval', (array) $values);
            if ($name === 'set-cookie') {
                foreach ($values as $cookie) {
                    $response->rawcookie($cookie);
                }
                continue;
            }
            $response->header($name, \implode(', ', $values));
        }
        $response->end((string) $answer->getBody());

        return $answer->getStatusCode();
    }
}
