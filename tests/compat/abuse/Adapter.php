<?php

namespace Tests\Compat\Abuse;

use Utopia\Abuse\Adapter\TimeLimit\None;
use Utopia\Abuse\Challenge\Identity;
use Utopia\Abuse\Challenge\ProofOfWork\Result as ProofResult;
use Utopia\Abuse\Challenge\ProofOfWork\Token as ProofToken;
use Utopia\Abuse\Challenge\Result as ChallengeResult;
use Utopia\Abuse\Challenge\Status;
use Utopia\Abuse\Challenge\Token;
use Utopia\Abuse\Result;

final class Adapter implements \Tests\Compat\Adapter, \Tests\Compat\Benchmarks
{
    public function operations(): array
    {
        return [
            'key.render' => static function (array $args) {
                $original = new None($args['pattern'], 1, 60);
                $first = $original->withParams((array) $args['params']);
                $next = $first->withParam($args['name'], $args['value']);

                return [$original->key(), $first->key(), $next->key()];
            },
            'outcome.new' => static function (array $args) {
                $result = new ChallengeResult(Status::from($args['status']));

                return [$result->status->value, $result->isValid()];
            },
            'proof.outcome' => static function (array $args) {
                $result = new ProofResult(Status::from($args['status']), [], $args['difficulty'], $args['elapsedMs']);

                return [$result->status->value, $result->isValid(), $result->difficulty, $result->elapsedMs];
            },
            'status.lookup' => static fn (array $args) => Status::tryFrom($args['value'])?->value,
            'token.new' => static fn (array $args) => new Token(...$args)->value,
            'proof.new' => static function (array $args) {
                $token = new ProofToken(...$args);

                return [$token->value, $token->nonce, $token->difficulty];
            },
            'identity.prefix' => static fn (array $args) => new Identity($args['v4'], $args['v6'])->ipPrefix($args['ip']),
            'identity.hash' => static fn (array $args) => new Identity()->userAgentHash($args['agent']),
            'result.window' => static fn (array $args) => array_values((array) Result::window(...$args)),
            'result.bucket' => static fn (array $args) => array_values((array) Result::bucket(...$args)),
        ];
    }

    public function benchmarks(): array
    {
        return [
            'outcome' => ['Construct and check a challenge result', static fn () => static fn () => new ChallengeResult(Status::Valid)->isValid()],
            'proofResult' => ['Construct and check a proof result', static fn () => static fn () => new ProofResult(Status::Replay, [], 8, 42)->isValid()],
            'status' => ['Look up a challenge status', static fn () => static fn () => Status::tryFrom('binding_mismatch')],
            'token' => ['Construct a challenge token', static fn () => static fn () => new Token('fixture')],
            'proof' => ['Construct a proof token', static fn () => static fn () => new ProofToken('fixture', 'sample', 9)],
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
