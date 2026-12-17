<?php

namespace Tests\Compat\Domains;

use Tests\Compat\Benchmarks;
use Utopia\Cache\Adapter\Memory;
use Utopia\Domains\Cache;
use Utopia\Domains\Registrar\Adapter\Mock;
use Utopia\Domains\Validator\PublicDomain;
use Utopia\Domains\Validator\RegistrableDomain;

final class Adapter implements \Tests\Compat\Adapter, Benchmarks
{
    public function operations(): array
    {
        return [];
    }

    public function benchmarks(): array
    {
        $cases = json_decode(file_get_contents(__DIR__ . '/fixtures.json'), true, flags: JSON_THROW_ON_ERROR);
        $benches = [];
        foreach ($cases as $name => $case) {
            $benches[$name] = [$name, static fn () => self::replay($name, $case)];
        }
        $body = $cases['opensrs_one']['body'];
        return $benches + [
            'opensrs_sign' => ['Sign one lookup envelope', static fn () => static fn () => md5(md5($body . 'key') . 'key')],
            'public' => ['Check the host of a public URL', static function () {
                $validator = new PublicDomain();
                return self::checked(static fn () => $validator->isValid('https://shop.example.co.uk/path'));
            }],
            'registrable' => ['Check a subdomain under a multi-label suffix', static function () {
                $validator = new RegistrableDomain();
                return self::checked(static fn () => $validator->isValid('shop.example.co.uk'));
            }],
            'namecom_quote' => ['Check the purchase quote from availability', static function () use ($cases) {
                $client = new Replay('namecom_one', $cases['namecom_one']);
                $provider = new \Utopia\Domains\Registrar\Adapter\NameCom('user', 'test', client: $client);
                $cache = new Cache(new \Utopia\Cache\Cache(new Memory()));
                $provider->setCache($cache);
                $domain = 'd1.example.org';
                $provider->available([$domain]);
                return self::checked(static function () use ($cache, $domain) {
                    $price = $cache->load($domain . '_1', 60)['new']['price'] ?? null;
                    return $price !== null && is_finite($price) && $price > 0;
                });
            }],
            'price_cache' => ['Read a warm premium price from the memory cache', static function () {
                $mock = new Mock();
                $mock->setCache(new Cache(new \Utopia\Cache\Cache(new Memory())));
                $read = static fn () => $mock->getPrice('premium.com');
                $read();
                $price = $read();
                if (!$price->premium || $price->price !== 5000.0) {
                    throw new \RuntimeException('Unexpected cached quote');
                }
                return $read;
            }],
        ];
    }

    private static function replay(string $name, array $case): callable
    {
        $client = new Replay($name, $case);
        $provider = str_starts_with($name, 'opensrs_')
            ? new \Utopia\Domains\Registrar\Adapter\OpenSRS('key', 'user', 'pass', client: $client)
            : new \Utopia\Domains\Registrar\Adapter\NameCom('user', 'test', client: $client);
        $domains = array_map(static fn ($i) => "d$i.example.org", range(1, $case['count']));
        $call = static function () use ($provider, $domains) {
            try {
                return $provider->available($domains);
            } catch (\Exception $e) {
                return $e->getCode();
            }
        };
        if ($call() !== $case['expected']) {
            throw new \LogicException("Unexpected result for $name");
        }
        $client->check = false;
        return $call;
    }

    private static function checked(callable $check): callable
    {
        if (!$check()) {
            throw new \RuntimeException('Expected a valid domain');
        }
        return $check;
    }
}

final class Replay implements \Psr\Http\Client\ClientInterface
{
    private ?\Utopia\Client\Client $client = null;
    public bool $check = true;

    public function __construct(private string $name, private array $case)
    {
        if (str_ends_with($name, '_loopback')) {
            $this->client = (new \Utopia\Client\Client(new \Utopia\Client\Adapter\Curl\Client()))->withConnectionReuse();
        }
    }

    public function sendRequest(\Psr\Http\Message\RequestInterface $request): \Psr\Http\Message\ResponseInterface
    {
        $body = (string) $request->getBody();
        if ($this->check) {
            $hash = hash('sha256', $body);
            if (isset($this->case['requests'])
                ? ($this->case['requests'][$hash] ?? null) !== $request->getHeaderLine('X-Signature')
                : $hash !== $this->case['hash']) {
                throw new \LogicException('Unexpected request or signature');
            }
        }
        if ($this->client) {
            $local = (new \Utopia\Psr7\Request\Factory())->createRequest('POST', "http://127.0.0.1:18996/$this->name");
            return $this->client->sendRequest($local->withBody($request->getBody()));
        }
        $reply = isset($this->case['other']) && str_contains($body, 'd2.example.org') ? $this->case['other'] : $this->case['reply'];
        return new \Utopia\Psr7\Response($this->case['status'], body: new \Utopia\Psr7\Stream($reply));
    }
}
