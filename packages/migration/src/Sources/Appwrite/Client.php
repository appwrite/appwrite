<?php

namespace Utopia\Migration\Sources\Appwrite;

use Appwrite\AppwriteException;
use Appwrite\Client as Base;
use Override;
use Swoole\Coroutine;
use Swoole\Coroutine\WaitGroup;
use Utopia\Client\Adapter\Curl\Client as Curl;
use Utopia\Client\Client as HttpClient;
use Utopia\Client\Destinations;
use Utopia\Migration\Target;

class Client extends Base
{
    private const string PROTOCOLS = 'http,https';

    /**
     * Requests sum() keeps open at once.
     */
    private const int CONCURRENCY = 16;

    private ?float $deadline = null;

    /**
     * @var (\Closure(string): array<string>)|null
     */
    private ?\Closure $resolver = null;

    private ?Destinations $destinations = null;

    /**
     * The resolver receives the endpoint URL and returns the CURLOPT_RESOLVE
     * entries ("host:port:address[,address]") every connection must use. It
     * throws to refuse the endpoint. While a resolver is set, requests never go
     * through a proxy, which would resolve the host itself.
     *
     * @param  (\Closure(string): array<string>)|null  $resolver
     */
    public function setResolver(?\Closure $resolver): static
    {
        $this->resolver = $resolver;
        $this->resetHttpClient();

        return $this;
    }

    /**
     * Confines the client's connections to these destinations, every redirect hop included.
     */
    public function setDestinations(Destinations $destinations): static
    {
        $this->destinations = $destinations;
        $this->resetHttpClient();

        return $this;
    }

    /**
     * Refuses every request started after this Unix timestamp.
     */
    public function setDeadline(?float $deadline): static
    {
        $this->deadline = $deadline;

        return $this;
    }

    /**
     * A cURL handle serves one request at a time, so a copy opens its own.
     */
    public function __clone(): void
    {
        $this->resetHttpClient();
    }

    /**
     * Adds up a count that takes one request per item. Inside a coroutine the
     * requests run in parallel, each worker with its own copy of the client.
     *
     * @template T
     * @param  array<T>  $items
     * @param  callable(self, T): int  $count
     */
    public function sum(array $items, callable $count): int
    {
        $total = 0;

        if (!\extension_loaded('swoole') || Coroutine::getCid() < 0) {
            foreach ($items as $item) {
                $total += $count($this, $item);
            }

            return $total;
        }

        $error = null;
        $workers = new WaitGroup();

        for ($worker = 0; $worker < \min(self::CONCURRENCY, \count($items)); $worker++) {
            $workers->add();
            \go(function () use (&$items, &$total, &$error, $count, $workers): void {
                $client = clone $this;

                try {
                    while ($error === null && $items !== []) {
                        $subtotal = $count($client, \array_pop($items));
                        $total += $subtotal;
                    }
                } catch (\Throwable $e) {
                    $error = $e;
                } finally {
                    $workers->done();
                }
            });
        }

        $workers->wait();

        if ($error !== null) {
            throw $error;
        }

        return $total;
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, mixed> $params
     */
    #[Override]
    public function call(
        string $method,
        string $path = '',
        array $headers = [],
        array $params = [],
        ?string $responseType = null
    ): mixed {
        if ($this->deadline !== null && \microtime(true) >= $this->deadline) {
            throw new AppwriteException('The deadline for requests to the source has passed.', 408);
        }

        return parent::call($method, $path, $headers, $params, $responseType);
    }

    #[Override]
    protected function createHttpClient(): HttpClient
    {
        $options = [
            CURLOPT_TIMEOUT_MS => 0,
            CURLOPT_MAXFILESIZE_LARGE => Target::MAX_RESPONSE_SIZE,
            CURLOPT_USERAGENT => php_uname('s').'-'.php_uname('r').':php-'.phpversion(),
            CURLOPT_PROTOCOLS_STR => self::PROTOCOLS,
            CURLOPT_REDIR_PROTOCOLS_STR => self::PROTOCOLS,
        ];

        if ($this->resolver !== null) {
            $options[CURLOPT_RESOLVE] = ($this->resolver)($this->endpoint);
            $options[CURLOPT_PROXY] = '';
        }

        $adapter = (new Curl(options: $options))->withConnectionReuse();

        $client = new HttpClient($adapter);

        if ($this->destinations !== null) {
            $client = $client->withDestinations($this->destinations);
        }

        if ($this->selfSigned) {
            $client = $client->withSslVerification(false);
        }

        if ($this->timeout !== null) {
            $client = $client->withTimeout($this->timeout);
        }

        if ($this->connectTimeout !== null) {
            $client = $client->withConnectTimeout($this->connectTimeout);
        }

        return $client;
    }
}
