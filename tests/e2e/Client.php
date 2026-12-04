<?php

namespace Tests\E2E;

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
        $responseHeaders = [];
        $ch = $this->handle($method, $path, $headers, $params, $followRedirects, $timeout, $responseHeaders);

        $responseBody = curl_exec($ch);

        try {
            $response = $this->response($ch, $method, $path, $params, $decode, $responseHeaders, $responseBody);
        } catch (\Throwable $error) {
            $responseHeaders['status-code'] = curl_getinfo($ch, CURLINFO_HTTP_CODE);
            $this->record($ch, $method, $path, $headers, $params, ['headers' => $responseHeaders, 'body' => $responseBody], $error->getMessage());
            throw $error;
        }
        $this->record($ch, $method, $path, $headers, $params, $response);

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

        $test = '';
        foreach (\debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS) as $frame) {
            if (\str_starts_with($frame['function'], 'test') && isset($frame['class'])) {
                $test = (isset($frame['object']) ? $frame['object']::class : $frame['class']) . '::' . $frame['function'];
            }
        }

        $line = \json_encode([
            'test' => $test,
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
     * Send several requests at the same time and return each response in request order.
     *
     * @param array<int, array{0: string, 1: string, 2: array<string, string>, 3: mixed}> $requests `[method, path, headers, params]` per request
     * @param bool $followRedirects
     * @return array<int, array{headers: array, cookies: array, body: mixed}>
     * @throws Exception
     */
    public function callConcurrently(array $requests, bool $decode = true, bool $followRedirects = true): array
    {
        $multi = curl_multi_init();
        $handles = [];
        $responseHeaders = [];

        foreach ($requests as $index => [$method, $path, $headers, $params]) {
            $responseHeaders[$index] = [];
            $handles[$index] = $this->handle($method, $path, $headers, $params, $followRedirects, 120, $responseHeaders[$index]);
            curl_multi_add_handle($multi, $handles[$index]);
        }

        do {
            $status = curl_multi_exec($multi, $running);
            if ($running) {
                curl_multi_select($multi);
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
                $failure ??= $error;
                continue;
            }
            $this->record($ch, $method, $path, $requests[$index][2], $params, $responses[$index]);
        }
        curl_multi_close($multi);

        if ($failure !== null) {
            throw $failure;
        }

        return $responses;
    }

    /**
     * Build a curl handle for a request; response headers are collected into `$responseHeaders` as it runs.
     *
     * @throws Exception
     */
    private function handle(string $method, string $path, array $headers, mixed $params, bool $followRedirects, int $timeout, array &$responseHeaders): \CurlHandle
    {
        $headers = array_merge($this->headers, $headers);
        $ch = curl_init($this->endpoint . $path . (($method == self::METHOD_GET && !empty($params)) ? '?' . http_build_query($params) : ''));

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
