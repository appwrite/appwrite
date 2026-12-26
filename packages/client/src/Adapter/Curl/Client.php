<?php

declare(strict_types=1);

namespace Utopia\Client\Adapter\Curl;

use CurlHandle;
use InvalidArgumentException;
use Psr\Http\Client\ClientExceptionInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseFactoryInterface;
use Psr\Http\Message\ResponseInterface;
use Psr\Http\Message\StreamFactoryInterface;
use Swoole\Coroutine;
use Swoole\Coroutine\System;
use Utopia\Client\Adapter;
use Utopia\Client\Destinations;
use Utopia\Client\Destinations\Anywhere;
use Utopia\Client\Exception\AdapterInitializationException;
use Utopia\Client\Exception\AdapterPreconditionException;
use Utopia\Client\Exception\ConnectionException;
use Utopia\Client\Exception\DestinationException;
use Utopia\Client\Exception\DnsException;
use Utopia\Client\Exception\InvalidResponseException;
use Utopia\Client\Exception\InvalidUriException;
use Utopia\Client\Exception\NetworkException;
use Utopia\Client\Exception\ProtocolException;
use Utopia\Client\Exception\ProxyException;
use Utopia\Client\Exception\TimeoutException;
use Utopia\Client\Exception\TlsException;
use Utopia\Client\Psr18\ResponseStreamingClientInterface;
use Utopia\Client\Redirect;
use Utopia\Client\Response\Builder as ResponseBuilder;
use Utopia\Client\Tls;
use Utopia\Psr7\Header;
use Utopia\Psr7\Method;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;
use ValueError;

class Client implements Adapter, ResponseStreamingClientInterface
{
    private const float DEFAULT_CONNECT_TIMEOUT = 5.0;

    private const float DEFAULT_TIMEOUT = 30.0;

    private const int TEMP_MEMORY = 2 * 1024 * 1024;

    private readonly ResponseBuilder $responseBuilder;

    private bool $reuseConnections = false;

    private bool $followRedirects = false;

    private int $maxHops = Redirect::MAX_HOPS;

    private ?CurlHandle $handle = null;

    private Destinations $destinations;

    /**
     * Native cURL options. Values override adapter defaults when keys overlap.
     *
     * @param array<int, mixed> $options
     */
    public function __construct(
        ResponseFactoryInterface $responseFactory = new Response\Factory(),
        StreamFactoryInterface $streamFactory = new Stream\Factory(),
        private array $options = [],
    ) {
        $this->options += [
            \CURLOPT_CONNECTTIMEOUT_MS => $this->milliseconds(self::DEFAULT_CONNECT_TIMEOUT),
            \CURLOPT_TIMEOUT_MS => $this->milliseconds(self::DEFAULT_TIMEOUT),
        ];

        $this->responseBuilder = new ResponseBuilder($responseFactory, $streamFactory);
        $this->destinations = new Anywhere();
    }

    public function __clone(): void
    {
        // Clones get their own handle and connection cache.
        $this->handle = null;
    }

    public function withDestinations(Destinations $destinations): static
    {
        $clone = clone $this;
        $clone->destinations = $destinations;

        return $clone;
    }

    public function withTimeout(float $seconds): static
    {
        $clone = clone $this;
        $clone->options[\CURLOPT_TIMEOUT_MS] = $this->milliseconds($seconds);

        return $clone;
    }

    public function withConnectTimeout(float $seconds): static
    {
        $clone = clone $this;
        $clone->options[\CURLOPT_CONNECTTIMEOUT_MS] = $this->milliseconds($seconds);

        return $clone;
    }

    public function withSslVerification(bool $enabled = true): static
    {
        $clone = clone $this;
        $clone->options[\CURLOPT_SSL_VERIFYPEER] = $enabled;
        $clone->options[\CURLOPT_SSL_VERIFYHOST] = $enabled ? 2 : 0;

        return $clone;
    }

    public function withCustomCA(string $path): static
    {
        $clone = clone $this;
        $clone->options[\CURLOPT_CAINFO] = $path;

        return $clone;
    }

    public function withCertificate(string $certPath, string $keyPath, ?string $passphrase = null): static
    {
        $clone = clone $this;
        $clone->options[\CURLOPT_SSLCERT] = $certPath;
        $clone->options[\CURLOPT_SSLKEY] = $keyPath;

        if ($passphrase !== null) {
            $clone->options[\CURLOPT_KEYPASSWD] = $passphrase;
        }

        return $clone;
    }

    public function withMinTlsVersion(Tls $version): static
    {
        $clone = clone $this;
        $clone->options[\CURLOPT_SSLVERSION] = match ($version) {
            Tls::V1_0 => \CURL_SSLVERSION_TLSv1_0,
            Tls::V1_1 => \CURL_SSLVERSION_TLSv1_1,
            Tls::V1_2 => \CURL_SSLVERSION_TLSv1_2,
            Tls::V1_3 => \CURL_SSLVERSION_TLSv1_3,
        };

        return $clone;
    }

    public function withConnectionReuse(bool $enabled = true): static
    {
        $clone = clone $this;
        $clone->reuseConnections = $enabled;

        return $clone;
    }

    public function withFollowRedirects(bool $enabled = true, int $maxHops = Redirect::MAX_HOPS): static
    {
        if ($maxHops < 0) {
            throw new ValueError('Redirect hop limit must be greater than or equal to zero.');
        }

        $clone = clone $this;
        $clone->followRedirects = $enabled;
        $clone->maxHops = $maxHops;

        return $clone;
    }

    /**
     * @throws ClientExceptionInterface
     */
    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $body = '';

        $parsed = $this->transfer($request, static function (string $chunk) use (&$body): void {
            $body .= $chunk;
        });

        return $this->responseBuilder->build(
            $parsed['status'],
            $parsed['reason'],
            $parsed['headers'],
            $body,
            $parsed['protocol'],
        );
    }

    public function supportsResponseStreaming(): bool
    {
        return true;
    }

    /**
     * @param callable(string): void $sink
     *
     * @throws ClientExceptionInterface
     */
    public function stream(RequestInterface $request, callable $sink, ?callable $onResponse = null): ResponseInterface
    {
        $parsed = $this->transfer($request, $sink, $onResponse);

        return $this->responseBuilder->build(
            $parsed['status'],
            $parsed['reason'],
            $parsed['headers'],
            '',
            $parsed['protocol'],
        );
    }

    /**
     * Run the transfer, forwarding each body chunk to $sink, and return the
     * parsed status line and headers. cURL invokes the write callback as data
     * arrives, so a streaming $sink sees the body chunk-by-chunk and the body
     * is never fully held in memory.
     *
     * @param callable(string): void $sink
     *
     * @return array{protocol: string, status: int, reason: string, headers: array<string, array<int, string>>}
     *
     * @throws ClientExceptionInterface
     */
    private function transfer(RequestInterface $request, callable $sink, ?callable $onResponse = null): array
    {
        // libcurl connects to a redirect target before the destination check sees it, so
        // under destinations that refuse a proxy each hop is resolved, checked and pinned
        // here before connecting, as the Swoole coroutine adapter does.
        if (!$this->followRedirects || $this->destinations->permitsProxy()) {
            return $this->exchange($request, $sink, $onResponse, $this->followRedirects);
        }

        $current = $request;

        // One curl transfer used to cover the whole chain, so its total timeout still
        // bounds every hop together rather than restarting at each one.
        $timeout = $this->options[\CURLOPT_TIMEOUT_MS] ?? 0;
        $deadline = \is_int($timeout) && $timeout > 0 ? \microtime(true) + $timeout / 1000 : null;

        for ($redirects = 0; ; $redirects++) {
            $redirect = null;
            $parsed = $this->exchange($current, $sink, $onResponse, false, $redirect, $deadline);

            if (!$redirect instanceof ResponseInterface) {
                return $parsed;
            }

            if ($redirects >= $this->maxHops) {
                throw new ProtocolException($request, 'Too many redirects.', \CURLE_TOO_MANY_REDIRECTS);
            }

            $current = $this->followTo($current, $redirect);
        }
    }

    /**
     * A single exchange, following redirects inside curl when $follow is set. When the
     * adapter follows redirects itself, a redirect response is returned through $redirect
     * without reaching $sink or $onResponse.
     *
     * @param callable(string): void $sink
     * @param-out ResponseInterface|null $redirect
     * @param float|null $deadline Unix time by which the whole redirect chain must finish
     *
     * @return array{protocol: string, status: int, reason: string, headers: array<string, array<int, string>>}
     *
     * @throws ClientExceptionInterface
     */
    private function exchange(RequestInterface $request, callable $sink, ?callable $onResponse, bool $follow, ?ResponseInterface &$redirect = null, ?float $deadline = null): array
    {
        $hop = $this->followRedirects && !$follow;
        $redirect = null;

        if (!\extension_loaded('curl')) {
            throw new AdapterPreconditionException($request, 'The curl extension is required.');
        }

        $uri = $request->getUri();

        if (!\in_array($uri->getScheme(), ['http', 'https'], true) || $uri->getHost() === '') {
            throw new InvalidUriException($request, 'Requests must use an absolute URI.');
        }

        // Skipped when the caller negotiates encoding themselves.
        $decompress = !$request->hasHeader(Header::ACCEPT_ENCODING);

        $headers = '';
        $refused = null;
        $handle = $this->handle($request);
        $notified = false;
        $builder = $this->responseBuilder;
        $notify = static function () use (&$notified, &$headers, $onResponse, $decompress, $request, $builder): void {
            if ($notified || $onResponse === null) {
                return;
            }

            $parsed = self::parseHeaderBlock($headers);
            if ($parsed['status'] < 200 || $parsed['status'] > 599) {
                throw new InvalidResponseException($request, 'Received an invalid final HTTP response.');
            }

            if ($decompress) {
                $parsed['headers'] = self::decoded($parsed['headers']);
            }

            $notified = true;
            $onResponse($builder->build($parsed['status'], $parsed['reason'], $parsed['headers'], '', $parsed['protocol']));
        };
        // Headers arrive before the body, so a redirect is known by its first chunk
        $checked = false;
        $redirected = static function () use ($hop, &$headers, $builder, &$checked, &$redirect): ?ResponseInterface {
            if (!$hop || $checked) {
                return $redirect;
            }

            $checked = true;
            $parsed = self::parseHeaderBlock($headers);
            $response = $builder->build($parsed['status'], $parsed['reason'], $parsed['headers'], '', $parsed['protocol']);

            return $redirect = Redirect::isRedirect($response) ? $response : null;
        };
        $exceeded = false;
        $options = $this->options($request, $headers, $refused, static function (string $chunk) use ($sink, $notify, $redirected): void {
            if ($redirected() instanceof ResponseInterface) {
                return;
            }

            $notify();
            $sink($chunk);
        }, $decompress, $exceeded, $follow);

        if ($deadline !== null) {
            $remaining = (int) \ceil(($deadline - \microtime(true)) * 1000);

            if ($remaining <= 0) {
                throw new TimeoutException($request, 'Operation timed out while following redirects.', \CURLE_OPERATION_TIMEDOUT);
            }

            $options[\CURLOPT_TIMEOUT_MS] = $remaining;
        }

        try {
            if (curl_setopt_array($handle, $options) === false) {
                throw new InvalidArgumentException('Unable to configure curl.');
            }

            $result = curl_exec($handle);
        } catch (ValueError $valueError) {
            throw new InvalidArgumentException($valueError->getMessage(), 0, $valueError);
        }

        if ($result === false) {
            $message = curl_error($handle);
            $code = curl_errno($handle);

            if ($refused !== null) {
                throw new DestinationException($request, "Connection to {$refused} refused: not an allowed destination.", $code);
            }

            if ($exceeded) {
                throw $this->networkException($request, 'Response body exceeds the maximum file size.', \CURLE_FILESIZE_EXCEEDED);
            }

            throw $this->networkException($request, $message === '' ? 'Curl request failed.' : $message, $code);
        }

        if (!preg_match("/\r\n\r\n|\n\n|\r\r/", $headers)) {
            throw new ConnectionException($request, 'Connection closed before a complete HTTP response was received.');
        }

        $parsed = self::parseHeaderBlock($headers);

        if ($parsed['status'] < 100 || $parsed['status'] > 599) {
            throw new InvalidResponseException($request, 'Received an invalid HTTP response.');
        }

        if ($decompress) {
            $parsed['headers'] = self::decoded($parsed['headers']);
        }

        if ($redirected() instanceof ResponseInterface) {
            return $parsed;
        }

        $notify();

        return $parsed;
    }

    /**
     * curl_reset() clears per-request options but keeps the handle's connection
     * cache, so a kept handle reuses the socket; a fresh handle starts anew.
     *
     * @throws ClientExceptionInterface
     */
    private function handle(RequestInterface $request): CurlHandle
    {
        if ($this->reuseConnections && $this->handle instanceof CurlHandle) {
            curl_reset($this->handle);

            return $this->handle;
        }

        $handle = curl_init();

        if (!$handle instanceof CurlHandle) {
            throw new AdapterInitializationException($request, 'Unable to initialize curl.');
        }

        if ($this->reuseConnections) {
            $this->handle = $handle;
        }

        return $handle;
    }

    /**
     * @param-out string             $headers
     * @param callable(string): void $sink
     *
     * @return array<int, mixed>
     */
    private function options(RequestInterface $request, string &$headers, ?string &$refused, callable $sink, bool $decompress, bool &$exceeded, bool $follow): array
    {
        // cURL checks CURLOPT_MAXFILESIZE against the bytes on the wire, before content decoding,
        // so a small compressed body could still expand past it in memory. The same cap is applied
        // to the bytes handed to the sink, which are the decoded ones.
        $limit = DecodedSizeLimit::fromOptions($this->options);

        $options = [
            \CURLOPT_URL => (string) $request->getUri(),
            \CURLOPT_CUSTOMREQUEST => $request->getMethod(),
            \CURLOPT_NOBODY => $request->getMethod() === Method::HEAD,
            \CURLOPT_HEADER => false,
            \CURLOPT_HTTPHEADER => $this->headers($request),
            \CURLOPT_HTTP_VERSION => \CURL_HTTP_VERSION_1_1,
            \CURLOPT_HEADERFUNCTION => static function (CurlHandle $handle, string $line) use (&$headers): int {
                unset($handle);
                $headers .= $line;

                return \strlen($line);
            },
            \CURLOPT_RETURNTRANSFER => false,
            \CURLOPT_WRITEFUNCTION => static function (CurlHandle $handle, string $chunk) use ($sink): int {
                unset($handle);
                $sink($chunk);

                return \strlen($chunk);
            },
        ];

        $body = $request->getBody();
        $size = $body->getSize();

        // Stream the body through a read callback so it is never fully held in
        // memory. cURL pulls it in chunks; we hand it the size when known so the
        // request carries Content-Length, and fall back to chunked otherwise.
        if ($size !== null && $size !== 0 && $size <= self::TEMP_MEMORY && \in_array($body->getMetadata('uri'), ['php://temp', 'php://memory'], true)) {
            // cURL keeps a copy of POSTFIELDS, so 307/308 redirects can resend it
            $options[\CURLOPT_POSTFIELDS] = (string) $body;

            if (!$request->hasHeader(Header::CONTENT_TYPE)) {
                $options[\CURLOPT_HTTPHEADER][] = 'Content-Type:';
            }
        } elseif ($size === 0 && \in_array($request->getMethod(), [Method::POST, Method::PUT, Method::PATCH], true)) {
            // Forced HTTP/1.1 sends no length for an empty body, and origins such
            // as Google's OAuth token endpoint refuse that with 411.
            $options[\CURLOPT_POSTFIELDS] = '';

            if (!$request->hasHeader(Header::CONTENT_TYPE)) {
                $options[\CURLOPT_HTTPHEADER][] = 'Content-Type:';
            }
        } elseif ($size !== 0) {
            if ($body->isSeekable()) {
                $body->rewind();
            }

            $options[\CURLOPT_UPLOAD] = true;
            $options[\CURLOPT_READFUNCTION] = static function (CurlHandle $handle, mixed $resource, int $length) use ($body): string {
                unset($handle, $resource);

                return $body->eof() ? '' : $body->read($length);
            };

            if ($size !== null) {
                $options[\CURLOPT_INFILESIZE] = $size;
            }
        } elseif ($size === 0 && !\in_array($request->getMethod(), [Method::GET, Method::HEAD, Method::OPTIONS], true)) {
            // Google and other strict origins answer POST without Content-Length with 411.
            $options[\CURLOPT_POSTFIELDS] = '';
        }

        // '' advertises every codec cURL was built with and decodes the response.
        if ($decompress) {
            $options[\CURLOPT_ENCODING] = '';
        }

        $merged = $this->options + $options;

        // Authoritative over any caller-supplied CURLOPT_FORBID_REUSE /
        // CURLOPT_FOLLOWLOCATION so constructor options cannot silently override
        // the helpers.
        $merged[\CURLOPT_FORBID_REUSE] = !$this->reuseConnections;
        $merged[\CURLOPT_FOLLOWLOCATION] = $follow;

        // The adapter owns the response body. PHP's cURL lets the last of these options win, so a caller's
        // CURLOPT_WRITEFUNCTION or CURLOPT_FILE was overridden by CURLOPT_RETURNTRANSFER and sent the body to
        // standard output, past the decoded-size cap. Set them last, and only the adapter's own.
        unset($merged[\CURLOPT_RETURNTRANSFER], $merged[\CURLOPT_FILE], $merged[\CURLOPT_WRITEFUNCTION]);
        $merged[\CURLOPT_RETURNTRANSFER] = false;
        $merged[\CURLOPT_WRITEFUNCTION] = $limit instanceof DecodedSizeLimit ? $limit->wrap($options[\CURLOPT_WRITEFUNCTION], $exceeded) : $options[\CURLOPT_WRITEFUNCTION];

        // Checked once connected, before anything is sent, against the address curl
        // actually connected to: every connection and every redirect hop. Authoritative
        // like the options above, so a constructor option cannot replace it.
        $destinations = $this->destinations;
        $merged[\CURLOPT_PREREQFUNCTION] = static function (CurlHandle $handle, string $address) use ($destinations, &$refused): int {
            if ($destinations->allows($address)) {
                return \CURL_PREREQFUNC_OK;
            }

            $refused = $address;

            return \CURL_PREREQFUNC_ABORT;
        };

        // Through a proxy the connected address is the proxy's, so ignore any the
        // environment configures unless the destination permits them.
        if (!$this->destinations->permitsProxy()) {
            $merged[\CURLOPT_PROXY] = '';

            // Checked before connecting too, so a refused host is never contacted and the
            // error cannot tell whether it would have answered. curl dials only the addresses
            // checked here, so DNS cannot answer differently at connect time.
            $merged[\CURLOPT_RESOLVE] = [$this->pin($request)];
        }

        if ($follow) {
            $merged[\CURLOPT_MAXREDIRS] = $this->maxHops;
        }

        return $merged;
    }

    /**
     * The request for the next hop, as the Swoole coroutine adapter builds it.
     *
     * @throws ClientExceptionInterface
     */
    private function followTo(RequestInterface $request, ResponseInterface $response): RequestInterface
    {
        $from = $request->getUri();

        try {
            $uri = Redirect::resolve($from, $response->getHeaderLine(Header::LOCATION));
        } catch (InvalidArgumentException $invalidArgumentException) {
            throw new InvalidUriException($request, 'Invalid redirect location.', 0, $invalidArgumentException);
        }

        if (!\in_array($uri->getScheme(), ['http', 'https'], true) || $uri->getHost() === '') {
            throw new InvalidUriException($request, 'Redirect location must be an absolute HTTP URI.');
        }

        $status = $response->getStatusCode();

        if (\in_array($status, [301, 302, 303], true) && !\in_array(\strtoupper($request->getMethod()), [Method::GET, Method::HEAD], true)) {
            $request = $request
                ->withMethod(Method::GET)
                ->withBody(new Stream\Factory()->createStream(''))
                ->withoutHeader(Header::CONTENT_LENGTH)
                ->withoutHeader(Header::CONTENT_TYPE);
        } else {
            $body = $request->getBody();

            if ($body->isSeekable()) {
                $body->rewind();
            }
        }

        $request = $request->withUri($uri)->withoutHeader(Header::HOST);

        if (Redirect::shouldStripSensitiveHeaders($from, $uri)) {
            return Redirect::withoutSensitiveHeaders($request);
        }

        return $request;
    }

    /**
     * The CURLOPT_RESOLVE entry pinning this request's host to the addresses the
     * destinations allow.
     *
     * @throws ClientExceptionInterface When the host does not resolve, or not to an allowed address
     */
    private function pin(RequestInterface $request): string
    {
        $uri = $request->getUri();
        $host = \trim($uri->getHost(), '[]');

        $found = [];
        if (\filter_var($host, FILTER_VALIDATE_IP) !== false) {
            $found[] = $host;
        } elseif (\extension_loaded('swoole') && Coroutine::getCid() > 0) {
            // getaddrinfo() would block every coroutine in the process. Both lookups share the
            // connect timeout, so a slow resolver cannot outlast it.
            $timeout = $this->options[\CURLOPT_CONNECTTIMEOUT_MS];
            $timeout = \is_int($timeout) ? $timeout / 1000 : self::DEFAULT_CONNECT_TIMEOUT;
            $deadline = \microtime(true) + $timeout;
            foreach ([AF_INET, AF_INET6] as $family) {
                $remaining = $timeout > 0 ? \max(0.001, $deadline - \microtime(true)) : -1;
                // getaddrinfo() needs a socket type and a service; any port works for the lookup
                $addresses = System::getaddrinfo($host, $family, SOCK_STREAM, STREAM_IPPROTO_TCP, '80', $remaining);
                $found = [...$found, ...(\is_array($addresses) ? $addresses : [])];
            }
        } elseif (!\extension_loaded('sockets')) {
            throw new AdapterPreconditionException($request, 'The sockets extension is required to resolve hosts for these destinations.');
        } else {
            // Outside a coroutine PHP gives getaddrinfo() no timeout, so the system resolver's own
            // limits (resolv.conf timeout and attempts) bound this lookup, not the connect timeout.
            // Accepted: requests that serve users (the API, webhooks, OAuth2, avatars) run in
            // coroutines and take the bounded branch above; this path is CLI tasks and tests.
            // A lookup that ends past the redirect-chain deadline still fails with a timeout
            // before connecting, in exchange().
            foreach (\socket_addrinfo_lookup($host, null, ['ai_socktype' => SOCK_STREAM]) ?: [] as $info) {
                $address = \socket_addrinfo_explain($info)['ai_addr'];
                $found[] = \is_array($address) ? $address['sin_addr'] ?? $address['sin6_addr'] ?? null : null;
            }
        }

        $found = \array_values(\array_filter($found, \is_string(...)));

        if ($found === []) {
            throw new DnsException($request, "Could not resolve host: {$host}", \CURLE_COULDNT_RESOLVE_HOST);
        }

        $allowed = \array_filter($found, $this->destinations->allows(...));

        if ($allowed === []) {
            // The same code as a refusal after connecting, so callers cannot tell which check refused
            throw new DestinationException($request, "Connection to {$found[0]} refused: not an allowed destination.", \CURLE_ABORTED_BY_CALLBACK);
        }

        $port = $uri->getPort() ?? ($uri->getScheme() === 'https' ? 443 : 80);

        return $uri->getHost() . ':' . $port . ':' . \implode(',', \array_map(fn (string $address): string => \str_contains($address, ':') ? "[{$address}]" : $address, $allowed));
    }

    private function milliseconds(float $seconds): int
    {
        if ($seconds < 0.0 || !is_finite($seconds)) {
            throw new ValueError('Timeout must be a finite number greater than or equal to zero.');
        }

        return (int) round($seconds * 1000);
    }

    private function networkException(RequestInterface $request, string $message, int $code): NetworkException
    {
        if ($code === \CURLE_OPERATION_TIMEDOUT) {
            return new TimeoutException($request, $message, $code);
        }

        if (\in_array($code, $this->curlCodes([
            'CURLE_COULDNT_RESOLVE_HOST',
            'CURLE_COULDNT_RESOLVE_PROXY',
        ]), true)) {
            return new DnsException($request, $message, $code);
        }

        if (\in_array($code, $this->curlCodes([
            'CURLE_PROXY',
            'CURLE_HTTP_PROXYTUNNEL',
        ]), true)) {
            return new ProxyException($request, $message, $code);
        }

        if (\in_array($code, $this->curlCodes([
            'CURLE_SSL_CONNECT_ERROR',
            'CURLE_PEER_FAILED_VERIFICATION',
            'CURLE_SSL_CACERT',
            'CURLE_SSL_PEER_CERTIFICATE',
            'CURLE_SSL_CACERT_BADFILE',
            'CURLE_SSL_CERTPROBLEM',
            'CURLE_SSL_CIPHER',
            'CURLE_SSL_ENGINE_NOTFOUND',
            'CURLE_SSL_ENGINE_SETFAILED',
            'CURLE_SSL_ENGINE_INITFAILED',
            'CURLE_USE_SSL_FAILED',
            'CURLE_SSL_SHUTDOWN_FAILED',
            'CURLE_SSL_CRL_BADFILE',
            'CURLE_SSL_ISSUER_ERROR',
            'CURLE_SSL_PINNEDPUBKEYNOTMATCH',
            'CURLE_SSL_INVALIDCERTSTATUS',
            'CURLE_SSL_CLIENTCERT',
            'CURLE_ECH_REQUIRED',
        ]), true)) {
            return new TlsException($request, $message, $code);
        }

        if (\in_array($code, $this->curlCodes([
            'CURLE_UNSUPPORTED_PROTOCOL',
            'CURLE_HTTP2',
            'CURLE_HTTP2_STREAM',
            'CURLE_HTTP3',
            'CURLE_QUIC_CONNECT_ERROR',
            'CURLE_WEIRD_SERVER_REPLY',
            'CURLE_BAD_CONTENT_ENCODING',
            'CURLE_CHUNK_FAILED',
            'CURLE_TOO_MANY_REDIRECTS',
            'CURLE_PARTIAL_FILE',
        ]), true)) {
            return new ProtocolException($request, $message, $code);
        }

        if (\in_array($code, $this->curlCodes([
            'CURLE_COULDNT_CONNECT',
            'CURLE_SEND_ERROR',
            'CURLE_RECV_ERROR',
            'CURLE_GOT_NOTHING',
            'CURLE_INTERFACE_FAILED',
            'CURLE_NO_CONNECTION_AVAILABLE',
            'CURLE_UNRECOVERABLE_POLL',
            'CURLE_AGAIN',
        ]), true)) {
            return new ConnectionException($request, $message, $code);
        }

        return new NetworkException($request, $message, $code);
    }

    /**
     * @param array<int, string> $names
     *
     * @return array<int, int>
     */
    private function curlCodes(array $names): array
    {
        $codes = [];

        foreach ($names as $name) {
            if (\defined($name)) {
                $code = \constant($name);

                if (\is_int($code)) {
                    $codes[] = $code;
                }
            }
        }

        return $codes;
    }

    /**
     * @return array<int, string>
     */
    private function headers(RequestInterface $request): array
    {
        $headers = [];

        foreach ($request->getHeaders() as $name => $values) {
            foreach ($values as $value) {
                $headers[] = $name . ': ' . $value;
            }
        }

        if (!$request->hasHeader('Host') && $request->getUri()->getHost() !== '') {
            $headers[] = 'Host: ' . $this->host($request);
        }

        // cURL sends Expect: 100-continue for bodies over 1 MiB and then waits up to a second
        // for a 100 response that many servers never send. An empty value drops the header.
        if (!$request->hasHeader('Expect')) {
            $headers[] = 'Expect:';
        }

        return $headers;
    }

    private function host(RequestInterface $request): string
    {
        $uri = $request->getUri();
        $port = $uri->getPort();

        if ($port === null) {
            return $uri->getHost();
        }

        return $uri->getHost() . ':' . $port;
    }

    /**
     * cURL decodes the body but leaves the original Content-Encoding and
     * Content-Length, which now misdescribe the plaintext body, so drop both
     * when an encoding was present.
     *
     * @param array<string, array<int, string>> $headers
     *
     * @return array<string, array<int, string>>
     */
    private static function decoded(array $headers): array
    {
        $encoded = false;

        foreach (array_keys($headers) as $name) {
            if (strcasecmp($name, Header::CONTENT_ENCODING) === 0) {
                $encoded = true;
            }
        }

        if (!$encoded) {
            return $headers;
        }

        foreach (array_keys($headers) as $name) {
            if (strcasecmp($name, Header::CONTENT_ENCODING) === 0 || strcasecmp($name, Header::CONTENT_LENGTH) === 0) {
                unset($headers[$name]);
            }
        }

        return $headers;
    }

    /**
     * @return array{protocol: string, status: int, reason: string, headers: array<string, array<int, string>>}
     */
    private static function parseHeaderBlock(string $headerBlock): array
    {
        $blocks = preg_split("/\r\n\r\n|\n\n|\r\r/", trim($headerBlock));
        $headers = $blocks === false ? [] : array_values(array_filter($blocks));
        $header = $headers === [] ? '' : array_last($headers);
        $lines = preg_split("/\r\n|\n|\r/", $header);
        $lines = $lines === false ? [] : $lines;

        $statusLine = array_shift($lines) ?? '';

        $protocol = '1.1';
        $status = 0;
        $reason = '';

        if (preg_match('/^HTTP\/(?P<protocol>\d+(?:\.\d+)?)\s+(?P<status>\d{3})(?:\s+(?P<reason>.*))?$/i', $statusLine, $matches) === 1) {
            $protocol = $matches['protocol'];
            $status = (int) $matches['status'];
            $reason = $matches['reason'] ?? '';
        }

        $parsedHeaders = [];

        foreach ($lines as $line) {
            if (!str_contains($line, ':')) {
                continue;
            }

            [$name, $value] = explode(':', $line, 2);
            $name = trim($name);

            if ($name === '') {
                continue;
            }

            $parsedHeaders[$name][] = trim($value);
        }

        return [
            'protocol' => $protocol,
            'status' => $status,
            'reason' => $reason,
            'headers' => $parsedHeaders,
        ];
    }
}
