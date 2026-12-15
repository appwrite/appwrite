<?php

namespace Tests\Compat\Domains;

use Tests\Compat\Benchmarks;
use Utopia\Cache\Adapter\Memory;
use Utopia\Domains\Cache;
use Utopia\Domains\Registrar\Adapter\Mock;
use Utopia\Domains\Validator\ApexDomain;
use Utopia\Domains\Validator\RegistrableDomain;

final class Adapter implements \Tests\Compat\Adapter, Benchmarks
{
    public function operations(): array
    {
        return [];
    }

    public function benchmarks(): array
    {
        return [
            'apex' => ['Check the public apex of a URL', static function () {
                $validator = new ApexDomain();
                return self::checked(static fn () => $validator->isValid('https://example.co.uk/path'));
            }],
            'registrable' => ['Check a subdomain under a multi-label suffix', static function () {
                $validator = new RegistrableDomain();
                return self::checked(static fn () => $validator->isValid('shop.example.co.uk'));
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

    private static function checked(callable $check): callable
    {
        if (!$check()) {
            throw new \RuntimeException('Expected a valid domain');
        }
        return $check;
    }
}
