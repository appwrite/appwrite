<?php

namespace Tests\Compat\Auth;

use Tests\Compat\Adapter as Base;
use Tests\Compat\Benchmarks;
use Utopia\Auth\Enums\AuthorizationDetail;
use Utopia\Auth\Enums\Claim;
use Utopia\Auth\Enums\Header;
use Utopia\Auth\Enums\Prompt;
use Utopia\Auth\OAuth2\Prompts;

final class Adapter implements Base, Benchmarks
{
    public function operations(): array
    {
        return [
            'enums.values' => static fn (array $args) => [
                'AuthorizationDetail' => array_column(AuthorizationDetail::cases(), 'value'),
                'Claim' => array_column(Claim::cases(), 'value'),
                'Header' => array_column(Header::cases(), 'value'),
            ],
            'prompt.try_from' => static fn (array $args) => Prompt::tryFrom($args['prompt'])?->value,
            'prompts.parse' => static function (array $args) {
                $prompts = Prompts::fromString($args['prompt']);
                return ['array' => $prompts->toArray(), 'string' => $prompts->toString()];
            },
            'prompts.contains' => static function (array $args) {
                $prompts = Prompts::fromString($args['prompt']);
                return $prompts->contains(Prompt::from($args['requested']));
            },
        ];
    }

    public function benchmarks(): array
    {
        return [
            'enums.lookup' => ['Look up a claim, a header and an authorization detail', static function () {
                $lookup = static fn () => [Claim::tryFrom('client_id'), Header::tryFrom('kid'), AuthorizationDetail::tryFrom('actions')];
                if ($lookup() !== [Claim::ClientId, Header::KeyId, AuthorizationDetail::Actions]) {
                    throw new \LogicException('Unexpected Auth enum lookup');
                }
                return $lookup;
            }],
            'prompts.parse' => ['Parse and serialize a repeated OIDC prompt list', static function () {
                $input = 'login consent select_account consent';
                $parsed = Prompts::fromString($input);
                if ($parsed->toArray() !== ['login', 'consent', 'select_account']) {
                    throw new \LogicException('Unexpected prompt parse result');
                }
                return static function () use ($input) {
                    $parsed = Prompts::fromString($input);
                    return [$parsed->toArray(), $parsed->toString()];
                };
            }],
        ];
    }
}
