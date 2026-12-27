<?php

namespace Tests\E2E;

use Appwrite\Auth\SigningKey;
use Appwrite\Utopia\Fetch\BodyMultipart;
use Exception;

class Client
{
    public const METHOD_GET = 'GET';
    public const METHOD_POST = 'POST';
    public const METHOD_PUT = 'PUT';
    public const METHOD_PATCH = 'PATCH';
    public const METHOD_DELETE = 'DELETE';
    public const METHOD_HEAD = 'HEAD';
    public const METHOD_OPTIONS = 'OPTIONS';

    /** The gateway run sets a PHP control endpoint and explicitly clears the direct Rust endpoint. */
    public static function usesRustGateway(): bool
    {
        return \getenv('_APP_E2E_RUST_ENDPOINT') === ''
            && (string) \getenv('_APP_E2E_PHP_ENDPOINT') !== '';
    }

    /**
     * Is Self Signed Certificates Allowed?
     *
     * @var bool
     */
    protected $selfSigned = false;

    /**
     * Service host name
     *
     * @var string
     */
    protected $endpoint = 'https://appwrite.test/v1';

    /**
     * Global Headers
     *
     * @var array
     */
    protected $headers = [
        'content-type' => '',
        'x-sdk-version' => 'appwrite:php:v1.0.7',
    ];

    /**
     * Every value of each response header, by curl handle, for the recording: a repeated header such as Set-Cookie keeps only its last value in a call's `headers`.
     *
     * @var array<int, array<string, list<string>>>
     */
    private array $recorded = [];

    /**
     * SDK constructor.
     */
    public function __construct()
    {
    }

    /**
     * Set Response Format
     *
     * @param string $value
     *
     * @return self $this
     */
    public function setResponseFormat(string $value): self
    {
        $this->addHeader('X-Appwrite-Response-Format', $value);

        return $this;
    }

    /**
     * @param string $endpoint
     * @return self $this
     */
    public function setEndpoint(string $endpoint): self
    {
        $this->endpoint = $endpoint;

        return $this;
    }

    /**
     * @return string
     */
    public function getEndpoint(): string
    {
        return $this->endpoint;
    }

    /**
     * @param string $key
     * @param string $value
     *
     * @return self $this
     */
    public function addHeader(string $key, string $value): self
    {
        $this->headers[strtolower($key)] = strtolower($value);

        return $this;
    }

    /**
     * Call
     *
     * Make an API call
     *
     * @param string $method
     * @param string $path
     * @param array $headers
     * @param mixed $params
     * @param bool $decode
     * @param bool $followRedirects
     * @param int $timeout
     * @return array
     * @throws Exception
     */
    public function call(string $method, string $path = '', array $headers = [], mixed $params = [], bool $decode = true, bool $followRedirects = true, int $timeout = 120): array
    {
        if ($method === self::METHOD_GET && self::usesRustGateway()
            && \preg_match('~^/(project|reports|migrations|webhooks)(/|$)~', $path)
        ) {
            $followRedirects = false;
        }

        $dryRun = $this->dryRun($method, $path, $headers, $params);

        $responseHeaders = [];
        $ch = $this->handle($method, $path, $headers, $params, $followRedirects, $timeout, $responseHeaders);

        $responseBody = curl_exec($ch);

        try {
            $response = $this->response($ch, $method, $path, $params, $decode, $responseHeaders, $responseBody);
        } catch (\Throwable $error) {
            $responseHeaders['status-code'] = curl_getinfo($ch, CURLINFO_HTTP_CODE);
            $this->record($ch, $method, $path, $headers, $params, ['headers' => $responseHeaders, 'body' => $responseBody], $error->getMessage());
            $this->recordDryRun($dryRun, $method, $path, ['headers' => $responseHeaders, 'body' => $responseBody], $error::class);
            throw $error;
        }
        $this->record($ch, $method, $path, $headers, $params, $response);
        $this->recordDryRun($dryRun, $method, $path, $response);

        return $response;
    }

    /**
     * Append the request and its response, or the error that kept it from being read, to `_APP_E2E_RECORD`'s directory, one JSON line per
     * request in a file per process, for comparing two runs of a suite (PHP and Rust serving it).
     */
    private function record(\CurlHandle $ch, string $method, string $path, array $headers, mixed $params, array $response, string $error = ''): void
    {
        $values = $this->recorded[\spl_object_id($ch)] ?? [];
        unset($this->recorded[\spl_object_id($ch)]);

        $directory = \getenv('_APP_E2E_RECORD');
        if ($directory === false || $directory === '') {
            return;
        }

        $line = \json_encode([
            'test' => $this->test(),
            'method' => $method,
            'path' => $path,
            'headers' => \array_change_key_case(\array_merge($this->headers, $headers), CASE_LOWER),
            'params' => $params,
            'status' => $response['headers']['status-code'] ?? 0,
            'responseHeaders' => \array_merge($response['headers'], \array_map(fn (array $all) => \count($all) === 1 ? $all[0] : $all, $values)),
            'body' => $response['body'],
            'error' => $error,
        ], JSON_PARTIAL_OUTPUT_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE);

        \file_put_contents($directory . '/' . \getmypid() . '.jsonl', $line . "\n", FILE_APPEND | LOCK_EX);
    }

    /**
     * The test the request is made for: the outermost `test*` method on the call stack.
     */
    private function test(): string
    {
        $test = '';
        foreach (\debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS) as $frame) {
            if (\str_starts_with($frame['function'], 'test') && isset($frame['class'])) {
                $test = (isset($frame['object']) ? $frame['object']::class : $frame['class']) . '::' . $frame['function'];
            }
        }

        return $test;
    }

    /**
     * With `_APP_E2E_DRY_RUN` set to the base URL of a Rust API in shadow mode, send a write to it as a dry run before the request itself
     * is made: the same method, path, headers and body, marked `X-Appwrite-Shadow: 1` and `X-Appwrite-Shadow-Effects: 1`, under the Host
     * of the real endpoint, with the shadow API's key (the HMAC of `rust-shadow` under the current signing key) in `X-Appwrite-Shadow-Key`. Only writes whose path starts
     * with one of `_APP_E2E_DRY_RUN_PATHS` (comma separated, `/v1/users` by default) are sent.
     *
     * Returns null when the request is not one to dry-run, else the dry run's `status`, `body` and `effects`, the `httpStatus` of the
     * answer that carried them, and the `error` that kept them from being read. It never throws: the request itself goes on whatever
     * happens here.
     *
     * @return array{status: int, body: mixed, effects: mixed, httpStatus: int, error: string}|null
     */
    private function dryRun(string $method, string $path, array $headers, mixed $params): ?array
    {
        $base = \getenv('_APP_E2E_DRY_RUN');
        if ($base === false || $base === '' || !\in_array($method, [self::METHOD_POST, self::METHOD_PUT, self::METHOD_PATCH, self::METHOD_DELETE], true)) {
            return null;
        }

        $endpoint = \parse_url($this->endpoint) ?: [];
        $prefix = \rtrim($endpoint['path'] ?? '', '/');
        $full = $prefix . \explode('?', $path, 2)[0];
        $paths = \getenv('_APP_E2E_DRY_RUN_PATHS');
        $matched = false;
        foreach (\explode(',', $paths === false || $paths === '' ? '/v1/users' : $paths) as $candidate) {
            $candidate = \rtrim(\trim($candidate), '/');
            if ($candidate !== '' && ($full === $candidate || \str_starts_with($full, $candidate . '/'))) {
                $matched = true;
                break;
            }
        }
        if (!$matched) {
            return null;
        }

        $result = ['status' => 0, 'body' => null, 'effects' => null, 'httpStatus' => 0, 'error' => ''];
        try {
            $extra = ['x-appwrite-shadow' => '1', 'x-appwrite-shadow-key' => \hash_hmac('sha256', 'rust-shadow', SigningKey::current()), 'x-appwrite-shadow-effects' => '1'];
            // The shadow API is reached by its own address: it resolves the project's domain from the Host the real request carries.
            $named = \array_filter(\array_keys(\array_merge($this->headers, $headers)), fn ($key) => \strtolower((string) $key) === 'host');
            if ($named === [] && isset($endpoint['host'])) {
                $extra['host'] = $endpoint['host'] . (isset($endpoint['port']) ? ':' . $endpoint['port'] : '');
            }
            $responseHeaders = [];
            $ch = $this->handle($method, $path, \array_merge($headers, $extra), $params, false, 60, $responseHeaders, \rtrim($base, '/') . $prefix);
            $body = \curl_exec($ch);
            unset($this->recorded[\spl_object_id($ch)]);
            $result['httpStatus'] = (int) \curl_getinfo($ch, CURLINFO_HTTP_CODE);
            if (!\is_string($body) || \curl_errno($ch)) {
                $result['error'] = \curl_error($ch) ?: 'no response';

                return $result;
            }
            $envelope = \json_decode($body, true);
            if ($result['httpStatus'] === 200 && \is_array($envelope) && \array_key_exists('status', $envelope) && \array_key_exists('effects', $envelope)) {
                $result['status'] = (int) $envelope['status'];
                $result['body'] = $envelope['body'] ?? null;
                $result['effects'] = $envelope['effects'];
            } else {
                // Not a dry run's answer: the shadow refused the write (a 405) or failed before it ran.
                $result['status'] = $result['httpStatus'];
                $result['body'] = $envelope ?? $body;
                $result['error'] = 'not a dry run';
            }
        } catch (\Throwable $error) {
            $result['error'] = $error::class;
        }

        return $result;
    }

    /**
     * Append a dry run and the request's own answer to `_APP_E2E_DRY_RUN_OUT`'s directory, one JSON line per pair in a file per process,
     * for `tests/e2e/dry-run/compare.py`. Secrets are redacted as the line is written ({@see Client::redact()}). `$batch` names the
     * requests sent at the same time, whose dry runs all start from the state before any of them.
     */
    private function recordDryRun(?array $dryRun, string $method, string $path, array $response, string $error = '', ?string $batch = null): void
    {
        if ($dryRun === null) {
            return;
        }

        try {
            $directory = \getenv('_APP_E2E_DRY_RUN_OUT');
            if ($directory === false || $directory === '') {
                $directory = \sys_get_temp_dir() . '/appwrite-e2e-dry-run';
            }
            if (!\is_dir($directory)) {
                @\mkdir($directory, 0777, true);
            }

            $effects = $dryRun['effects'];
            foreach (\is_array($effects) && \is_array($effects['database'] ?? null) ? $effects['database'] : [] as $index => $write) {
                // An authenticator's `data` holds its TOTP secret or passkey credential, a challenge's `code` what was sent to the user.
                if (\is_array($write) && \is_array($write['document'] ?? null) && \in_array($write['collection'] ?? '', ['authenticators', 'challenges'], true)) {
                    foreach (['data', 'code'] as $key) {
                        if (isset($write['document'][$key])) {
                            $effects['database'][$index]['document'][$key] = self::redact($write['document'][$key], true);
                        }
                    }
                }
            }

            $line = \json_encode([
                'test' => $this->test(),
                'batch' => $batch,
                'method' => $method,
                'path' => $path,
                'status' => $response['headers']['status-code'] ?? 0,
                'body' => self::redact(self::parsed($response['body'] ?? null)),
                'error' => $error,
                'dryRun' => [
                    'status' => $dryRun['status'],
                    'body' => self::redact(self::parsed($dryRun['body'])),
                    'effects' => self::redact($effects),
                    'httpStatus' => $dryRun['httpStatus'],
                    'error' => $dryRun['error'],
                ],
            ], JSON_PARTIAL_OUTPUT_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE);

            \file_put_contents($directory . '/' . \getmypid() . '.jsonl', $line . "\n", FILE_APPEND | LOCK_EX);
        } catch (\Throwable) {
            // The recording is best effort: the test goes on.
        }
    }

    /**
     * A body as it is recorded: one the caller asked for undecoded is decoded when it is JSON, so its secrets are found by their keys,
     * and any other text is replaced by `<text:N>`, N being its length, as nothing says what it holds.
     */
    private static function parsed(mixed $body): mixed
    {
        if (!\is_string($body) || $body === '') {
            return $body;
        }
        $decoded = \json_decode($body, true);

        return \is_array($decoded) ? $decoded : '<text:' . \strlen($body) . '>';
    }

    /**
     * Parts of a key, in lower case, whose values are secrets wherever they appear: passwords and their hashes, salts and history, session, token and key secrets,
     * JWTs, recovery codes, OAuth2 tokens and credentials.
     */
    private const SECRETS = ['password', 'secret', 'jwt', 'recoverycodes', 'accesstoken', 'refreshtoken', 'salt', 'signerkey', 'signaturekey', 'httppass', 'apikey', 'authkey', 'credentials', 'cookie', 'x-appwrite-key'];

    /**
     * Keys that are secrets only under exactly this name.
     */
    private const SECRETS_EXACT = ['code', 'otp'];

    private static function secret(string $key): bool
    {
        $key = \strtolower($key);
        if (\in_array($key, self::SECRETS_EXACT, true)) {
            return true;
        }
        foreach (self::SECRETS as $part) {
            if (\str_contains($key, $part)) {
                return true;
            }
        }

        return false;
    }

    /**
     * `$value` with every secret string replaced by `<redacted:N>`, N being its length: enough to tell that two answers both carry one
     * of the same shape, and nothing more. Empty strings, numbers, booleans and nulls are kept, as they say whether a secret is set.
     */
    private static function redact(mixed $value, bool $secret = false): mixed
    {
        if (\is_array($value)) {
            $redacted = [];
            foreach ($value as $key => $item) {
                $redacted[$key] = self::redact($item, $secret || (\is_string($key) && self::secret($key)));
            }

            return $redacted;
        }

        return $secret && \is_string($value) && $value !== '' ? '<redacted:' . \strlen($value) . '>' : $value;
    }

    /**
     * Send several requests at the same time and return each response in request order.
     *
     * @param array<int, array{0: string, 1: string, 2: array<string, string>, 3: mixed, 4?: string}> $requests `[method, path, headers, params, endpoint?]` per request
     * @param (callable(): void)|null $onProgress Runs while the batch is in flight, including while requests are blocked.
     * @param bool $followRedirects
     * @return array<int, array{headers: array, cookies: array, body: mixed}>
     * @throws Exception
     */
    public function callConcurrently(array $requests, bool $decode = true, bool $followRedirects = true, ?callable $onProgress = null): array
    {
        // Each write is dry-run before any request of the batch is made: the dry runs all see the state the batch starts from.
        $dryRuns = [];
        foreach ($requests as $index => [$method, $path, $headers, $params]) {
            $dryRuns[$index] = $this->dryRun($method, $path, $headers, $params);
        }
        $batch = \uniqid('', true);

        $multi = curl_multi_init();
        $handles = [];
        $responseHeaders = [];

        foreach ($requests as $index => [$method, $path, $headers, $params]) {
            $responseHeaders[$index] = [];
            $handles[$index] = $this->handle($method, $path, $headers, $params, $followRedirects, 120, $responseHeaders[$index], $requests[$index][4] ?? null);
            curl_multi_add_handle($multi, $handles[$index]);
        }

        do {
            $status = curl_multi_exec($multi, $running);
            if ($running) {
                if ($onProgress !== null) {
                    $onProgress();
                }
                curl_multi_select($multi, $onProgress === null ? 1.0 : 0.02);
            }
        } while ($running && $status === CURLM_OK);

        $responses = [];
        $failure = null;
        foreach ($handles as $index => $ch) {
            curl_multi_remove_handle($multi, $ch);
            [$method, $path, , $params] = $requests[$index];
            $body = curl_multi_getcontent($ch);
            try {
                $responses[$index] = $this->response($ch, $method, $path, $params, $decode, $responseHeaders[$index], $body);
            } catch (\Throwable $error) {
                $responseHeaders[$index]['status-code'] = curl_getinfo($ch, CURLINFO_HTTP_CODE);
                $this->record($ch, $method, $path, $requests[$index][2], $params, ['headers' => $responseHeaders[$index], 'body' => $body], $error->getMessage());
                $this->recordDryRun($dryRuns[$index], $method, $path, ['headers' => $responseHeaders[$index], 'body' => $body], $error::class, $batch);
                $failure ??= $error;
                continue;
            }
            $this->record($ch, $method, $path, $requests[$index][2], $params, $responses[$index]);
            $this->recordDryRun($dryRuns[$index], $method, $path, $responses[$index], '', $batch);
        }
        curl_multi_close($multi);

        if ($failure !== null) {
            throw $failure;
        }

        return $responses;
    }

    /**
     * Build a curl handle for a request; response headers are collected into `$responseHeaders` as it runs. `$endpoint` sends it
     * somewhere else than the client's endpoint.
     *
     * @throws Exception
     */
    private function handle(string $method, string $path, array $headers, mixed $params, bool $followRedirects, int $timeout, array &$responseHeaders, ?string $endpoint = null): \CurlHandle
    {
        $headers = array_merge($this->headers, $headers);
        $ch = curl_init(($endpoint ?? $this->endpoint) . $path . (($method == self::METHOD_GET && !empty($params)) ? '?' . http_build_query($params) : ''));

        if (isset($params['queries'])) {
            foreach ($params['queries'] as $value) {
                if (!is_string($value)) {
                    throw new Exception('Queries must be converted to strings');
                }
            }
        }

        $query = match ($headers['content-type']) {
            'application/json' => json_encode($params),
            'multipart/form-data' => $this->flatten($params),
            'application/graphql' => $params[0],
            'text/plain' => $params,
            'image/png' => $params,
            // DRM licence requests go up exactly as the device's DRM module wrote them.
            'application/octet-stream' => $params,
            'text/xml; charset=utf-8' => $params,
            default => http_build_query($params),
        };

        $formattedHeaders = [];
        foreach ($headers as $key => $value) {
            if (strtolower($key) === 'accept-encoding') {
                curl_setopt($ch, CURLOPT_ENCODING, $value);
                continue;
            } else {
                $formattedHeaders[] = $key . ': ' . $value;
            }
        }

        curl_setopt($ch, CURLOPT_PATH_AS_IS, 1);
        curl_setopt($ch, CURLOPT_CUSTOMREQUEST, $method);
        curl_setopt($ch, CURLOPT_RETURNTRANSFER, 1);
        curl_setopt($ch, CURLOPT_FOLLOWLOCATION, $followRedirects);
        curl_setopt($ch, CURLOPT_USERAGENT, 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/70.0.3538.77 Safari/537.36');
        curl_setopt($ch, CURLOPT_HTTPHEADER, $formattedHeaders);
        curl_setopt($ch, CURLOPT_CONNECTTIMEOUT, 0);
        curl_setopt($ch, CURLOPT_TIMEOUT, $timeout);
        curl_setopt($ch, CURLOPT_COOKIEFILE, ''); // enable in-memory RFC 6265 cookie engine
        curl_setopt($ch, CURLOPT_HEADERFUNCTION, function ($curl, $header) use (&$responseHeaders) {
            $len = strlen($header);
            $header = explode(':', $header, 2);

            if (count($header) < 2) { // ignore invalid headers
                if (\str_starts_with($header[0], 'HTTP/')) {
                    // A new response: the one before it was a redirect on the way here
                    unset($this->recorded[\spl_object_id($curl)]);
                }

                return $len;
            }

            $responseHeaders[strtolower(trim($header[0]))] = trim($header[1]);
            $this->recorded[\spl_object_id($curl)][strtolower(trim($header[0]))][] = trim($header[1]);

            return $len;
        });

        if ($method === self::METHOD_HEAD) {
            curl_setopt($ch, CURLOPT_NOBODY, true); // This is crucial for HEAD requests
            curl_setopt($ch, CURLOPT_HEADER, false);
        } else {
            curl_setopt($ch, CURLOPT_NOBODY, false);
        }

        if ($method != self::METHOD_GET && $method != self::METHOD_HEAD) {
            curl_setopt($ch, CURLOPT_POSTFIELDS, $query);
        }

        // Allow self-signed certificates
        if ($this->selfSigned) {
            curl_setopt($ch, CURLOPT_SSL_VERIFYHOST, false);
            curl_setopt($ch, CURLOPT_SSL_VERIFYPEER, false);
        }

        return $ch;
    }

    /**
     * Turn a finished curl handle into the `headers`, `cookies` and `body` array every call returns.
     *
     * @throws Exception
     */
    private function response(\CurlHandle $ch, string $method, string $path, mixed $params, bool $decode, array $responseHeaders, string|bool|null $responseBody): array
    {
        $cookies = [];
        $responseType   = $responseHeaders['content-type'] ?? '';
        $responseStatus = curl_getinfo($ch, CURLINFO_HTTP_CODE);

        foreach (curl_getinfo($ch, CURLINFO_COOKIELIST) as $line) {
            $parts = explode("\t", $line);
            $cookies[$parts[5]] = $parts[6] ?? '';
        }

        if ($decode && $method !== self::METHOD_HEAD) {
            $strpos = strpos($responseType, ';');
            $strpos = \is_bool($strpos) ? \strlen($responseType) : $strpos;
            switch (substr($responseType, 0, $strpos)) {
                case 'multipart/form-data':
                    $boundary = \explode('boundary=', $responseHeaders['content-type'])[1] ?? '';
                    $multipartResponse = new BodyMultipart($boundary);
                    $multipartResponse->load(\is_string($responseBody) ? $responseBody : '');

                    $responseBody = $multipartResponse->getParts();
                    break;
                case 'application/json':
                    if (!\is_string($responseBody)) {
                        throw new Exception('Response is not a valid JSON.');
                    }

                    $json = json_decode($responseBody, true);

                    if ($json === null) {
                        throw new Exception('Failed to parse response: ' . $responseBody);
                    }

                    $responseBody = $json;
                    $json = null;
                    break;
            }
        } elseif ($method === self::METHOD_HEAD) {
            // For HEAD requests, always set body to empty string regardless of decode flag
            $responseBody = '';
        }

        if ((curl_errno($ch)/* || 200 != $responseStatus*/)) {
            throw new Exception(curl_error($ch) . ' with status code ' . $responseStatus, $responseStatus);
        }

        $responseHeaders['status-code'] = $responseStatus;

        if ($responseStatus === 500) {
            echo 'Server error(' . $method . ': ' . $path . '. Params: ' . json_encode($params) . '): ' . json_encode($responseBody) . '\n';
        }

        return [
            'headers' => $responseHeaders,
            'cookies' => $cookies,
            'body' => $responseBody
        ];
    }

    /**
     * Flatten params array to PHP multiple format
     *
     * @param array $data
     * @param string $prefix
     * @return array
     */
    protected function flatten(array $data, string $prefix = ''): array
    {
        $output = [];

        foreach ($data as $key => $value) {
            $finalKey = $prefix ? "{$prefix}[{$key}]" : $key;

            if (is_array($value)) {
                $output += $this->flatten($value, $finalKey); // @todo: handle name collision here if needed
            } else {
                $output[$finalKey] = $value;
            }
        }

        return $output;
    }
}
