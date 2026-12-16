<?php

namespace Tests\Compat\Auth;

use Tests\Compat\Adapter as Base;
use Tests\Compat\Benchmarks;
use Utopia\Auth\Enums\Prompt;
use Utopia\Auth\OAuth2\Prompts;

final class Adapter implements Base, Benchmarks
{
    public function operations(): array
    {
        return [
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
