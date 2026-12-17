<?php

namespace Tests\Compat\Abuse;

use Utopia\Abuse\Challenge\Identity;
use Utopia\Abuse\Result;

final class Adapter implements \Tests\Compat\Adapter, \Tests\Compat\Benchmarks
{
    public function operations(): array
    {
        return [
            'identity.prefix' => static fn (array $args) => new Identity($args['v4'], $args['v6'])->ipPrefix($args['ip']),
            'identity.hash' => static fn (array $args) => new Identity()->userAgentHash($args['agent']),
            'result.window' => static fn (array $args) => array_values((array) Result::window(...$args)),
            'result.bucket' => static fn (array $args) => array_values((array) Result::bucket(...$args)),
        ];
    }

    public function benchmarks(): array
    {
        return [
            'ipv4' => ['Compute an IPv4 prefix', static function () {
                $identity = new Identity();

                return static fn () => $identity->ipPrefix('203.0.113.45');
            }],
            'ipv6' => ['Compute an IPv6 prefix', static function () {
                $identity = new Identity();

                return static fn () => $identity->ipPrefix('2001:db8:abcd:1234::1');
            }],
            'agent' => ['Hash a User-Agent', static function () {
                $identity = new Identity();

                return static fn () => $identity->userAgentHash('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36');
            }],
            'fixed' => ['Compute a fixed window verdict below the limit',
                static fn () => static fn () => Result::window(3, 1, 960, 60)],
            'sliding' => ['Compute a sliding window verdict at the limit',
                static fn () => static fn () => Result::window(3, 3, 960, 60)],
            'bucket' => ['Compute a token bucket verdict after a fractional refill',
                static fn () => static fn () => Result::bucket(2, 0.1, 1.5, 1000.0, true)],
        ];
    }
}
